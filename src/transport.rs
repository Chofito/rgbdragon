//! Transporte exclusivo de identificación. Sin API para enviar bytes arbitrarios.
use crate::device::{Device, Route};
use crate::protocol::{self, Answer, Request};
use crate::windows;
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::thread;
use std::time::{Duration, Instant};
use windows_sys::Win32::Devices::HumanInterfaceDevice::{HidD_GetFeature, HidD_SetFeature};
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows_sys::Win32::System::IO::CancelSynchronousIo;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::core::w;

const DEADLINE: Duration = Duration::from_secs(3);

struct Deadline {
    end: Instant,
    cancelled: AtomicBool,
}

impl Deadline {
    fn check(&self) -> io::Result<()> {
        if self.cancelled.load(Ordering::Acquire) || Instant::now() >= self.end {
            Err(io::Error::new(io::ErrorKind::TimedOut, "Plazo agotado."))
        } else {
            Ok(())
        }
    }
}

fn single_session() -> Result<OwnedHandle, String> {
    // SAFETY: nombre estático NUL, sin propietario. La existencia del objeto
    // serializa instancias de esta CLI hasta el cierre del último handle.
    let raw = unsafe { CreateMutexW(std::ptr::null(), 0, w!("Local\\chofikeyboard-identify")) };
    if raw.is_null() {
        return Err(io::Error::last_os_error().to_string());
    }
    // SAFETY: se consulta el error antes de cualquier otra llamada de Windows.
    let existed = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    // SAFETY: el handle recién creado se cierra una vez, incluso ante error.
    let lock = unsafe { OwnedHandle::from_raw_handle(raw) };
    if existed {
        return Err("Otra instancia está consultando el teclado.".into());
    }
    Ok(lock)
}

pub fn query(d: Device, route: Route, identify: bool) -> Result<Answer, String> {
    let lock = single_session()?;
    let (tx, rx) = mpsc::sync_channel(1);
    let end = Instant::now() + DEADLINE;
    let deadline = Arc::new(Deadline {
        end,
        cancelled: AtomicBool::new(false),
    });
    let worker_deadline = Arc::clone(&deadline);
    let worker = thread::spawn(move || {
        let _lock = lock;
        let result = windows::open_verified(&d, route)
            .map_err(|e| e.to_string())
            .and_then(|mut file| {
                protocol::run(route, identify, |req| {
                    if req == Request::RadioIdentity {
                        // Pausa entre las dos consultas, no un reintento.
                        eprintln!("Enlace activo. Pausa de 1 s antes de la identidad.");
                        thread::sleep(Duration::from_secs(1));
                    }
                    exchange(&mut file, route, req, &worker_deadline).map_err(|e| e.to_string())
                })
            });
        let _ = tx.send(result);
    });
    match rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
        Ok(result) => {
            worker
                .join()
                .map_err(|_| "Fallo al cerrar el transporte.")?;
            result
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => Err("Se interrumpió el transporte.".into()),
        Err(mpsc::RecvTimeoutError::Timeout) => {
            deadline.cancelled.store(true, Ordering::Release);
            // Los intentos son de cancelación local, nunca de envío. El hilo
            // conserva el mutex y el handle hasta terminar. Ante un controlador
            // atascado acotar la espera de cierre a 250 ms y salir de la CLI.
            for _ in 0..10 {
                // SAFETY: solo el hilo privado de esta consulta, handle vivo.
                let cancelled = unsafe { CancelSynchronousIo(worker.as_raw_handle()) };
                if cancelled != 0 {
                    eprintln!("Cancelación de E/S solicitada a Windows.");
                }
                if !matches!(
                    rx.recv_timeout(Duration::from_millis(25)),
                    Err(mpsc::RecvTimeoutError::Timeout)
                ) {
                    let _ = worker.join();
                    break;
                }
            }
            Err("Tiempo agotado. Sin reenvío. Estado desconocido.".into())
        }
    }
}

fn exchange(
    file: &mut File,
    route: Route,
    req: Request,
    deadline: &Deadline,
) -> io::Result<Vec<u8>> {
    let frame = req.frame();
    req.validate(route, frame).map_err(io::Error::other)?;
    match req {
        Request::UsbIdentity => {
            let handle = file.as_raw_handle();
            eprintln!("TX USB Feature {:02X?} + 512 ceros", &frame[..8]);
            deadline.check()?;
            // SAFETY: se ha verificado Feature 520, ID 06. Búfer inmutable
            // con la única consulta USB admitida, válido durante la llamada.
            if !unsafe { HidD_SetFeature(handle, frame.as_ptr().cast(), frame.len() as u32) } {
                return Err(io::Error::last_os_error());
            }
            thread::sleep(Duration::from_millis(50));
            let mut reply = vec![0u8; 520];
            reply[0] = 6;
            deadline.check()?;
            // SAFETY: buffer nuevo, ID en el primer byte y tamaño del descriptor.
            if !unsafe { HidD_GetFeature(handle, reply.as_mut_ptr().cast(), reply.len() as u32) } {
                return Err(io::Error::last_os_error());
            }
            eprintln!(
                "RX USB Feature [0..14] {:02X?} (resto omitido)",
                &reply[..14]
            );
            Ok(reply)
        }
        Request::Link | Request::RadioIdentity => {
            eprintln!("TX 2.4G Output {frame:02X?}");
            deadline.check()?;
            // Una sola llamada. Una escritura parcial es terminal.
            if file.write(frame)? != frame.len() {
                return Err(io::Error::other("Salida HID incompleta."));
            }
            eprintln!(
                "Windows completó la salida de {} bytes. Esperando respuesta.",
                frame.len()
            );
            // Notificaciones espontáneas del receptor pueden preceder a la respuesta.
            for _ in 0..8 {
                deadline.check()?;
                let mut reply = [0u8; 20];
                if file.read(&mut reply)? != reply.len() {
                    return Err(io::Error::other("Entrada HID incompleta."));
                }
                if reply[0] == 0x13 && reply[1] != frame[1] && matches!(reply[1], 7 | 10) {
                    eprintln!("RX 2.4G notificación ajena omitida ({:02X})", reply[1]);
                    continue;
                }
                eprintln!("RX 2.4G Input {reply:02X?}");
                return Ok(reply.to_vec());
            }
            Err(io::Error::other("Sin respuesta asociada. Sin reenvío."))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancelled_or_expired_session_prevents_further_io() {
        let active = Deadline {
            end: Instant::now() + DEADLINE,
            cancelled: AtomicBool::new(false),
        };
        assert!(active.check().is_ok());
        active.cancelled.store(true, Ordering::Release);
        assert!(active.check().is_err());
        let expired = Deadline {
            end: Instant::now(),
            cancelled: AtomicBool::new(false),
        };
        assert!(expired.check().is_err());
    }
}
