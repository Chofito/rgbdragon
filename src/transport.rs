//! Transporte limitado a consultas y al cuadro Live. Sin API para enviar bytes arbitrarios.
use crate::device::{Device, Route};
use crate::live::{self, Link};
use crate::protocol::{self, Action, Answer, Request};
use crate::windows;
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::thread;
use std::time::{Duration, Instant};
use windows_sys::Win32::Devices::HumanInterfaceDevice::{
    HidD_FlushQueue, HidD_GetFeature, HidD_SetFeature,
};
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows_sys::Win32::System::IO::CancelSynchronousIo;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::core::w;

const DEADLINE: Duration = Duration::from_secs(3);
const PROFILE_DEADLINE: Duration = Duration::from_secs(8);
// Se renueva con cada cuadro aceptado. Cubre las consultas y pausas finales, unos 7 s.
const LIVE_DEADLINE: Duration = Duration::from_secs(13);

struct Deadline {
    end: Mutex<Instant>,
    cancelled: AtomicBool,
}

impl Deadline {
    fn new(limit: Duration) -> Self {
        Self {
            end: Mutex::new(Instant::now() + limit),
            cancelled: AtomicBool::new(false),
        }
    }

    fn remaining(&self) -> Duration {
        // Un hilo caído no debe alargar el plazo.
        self.end
            .lock()
            .map(|end| end.saturating_duration_since(Instant::now()))
            .unwrap_or_default()
    }

    /// Una sesión cancelada o vencida no se reactiva.
    fn renew(&self, limit: Duration) -> io::Result<()> {
        let now = Instant::now();
        match self.end.lock() {
            Ok(mut end) if *end > now && !self.cancelled.load(Ordering::Acquire) => {
                *end = now + limit;
                Ok(())
            }
            _ => Err(io::Error::new(io::ErrorKind::TimedOut, "Plazo agotado.")),
        }
    }

    fn pause(&self, duration: Duration) -> io::Result<()> {
        self.check()?;
        if self.remaining() <= duration {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "Plazo insuficiente para la pausa. Sin envío adicional.",
            ));
        }
        thread::sleep(duration);
        self.check()
    }

    fn check(&self) -> io::Result<()> {
        if self.cancelled.load(Ordering::Acquire) || self.remaining().is_zero() {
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

pub fn query(d: Device, route: Route, action: Action) -> Result<Answer, String> {
    let limit = if action == Action::Profile {
        PROFILE_DEADLINE
    } else {
        DEADLINE
    };
    supervised(d, route, limit, move |file, deadline| {
        protocol::session(route, action, |req| ask(file, route, req, deadline))
    })
}

/// Color temporal por USB. El plan fija el origen del color y la duración.
pub fn live(d: Device, plan: live::Plan) -> Result<live::Outcome, String> {
    let stop = Arc::new(AtomicBool::new(false));
    if plan.waits_for_enter() {
        let stop = Arc::clone(&stop);
        thread::spawn(move || {
            // Sin consola, la lectura termina enseguida y no se llega a enviar color.
            let _ = io::stdin().read_line(&mut String::new());
            stop.store(true, Ordering::Release);
        });
    }
    supervised(d, Route::Usb, LIVE_DEADLINE, move |file, deadline| {
        // Si no hay audio, falla antes de enviar nada.
        let mut paint = plan.paint()?;
        let mut link = UsbLive {
            file,
            deadline,
            start: Instant::now(),
            sent: 0,
            verbose: !plan.waits_for_enter(),
            stop,
        };
        live::run(&mut link, &plan, &mut paint)
    })
}

struct UsbLive<'a> {
    file: &'a mut File,
    deadline: &'a Deadline,
    start: Instant,
    sent: u32,
    verbose: bool,
    stop: Arc<AtomicBool>,
}

impl Link for UsbLive<'_> {
    fn ask(&mut self, req: Request) -> Result<Vec<u8>, String> {
        ask(self.file, Route::Usb, req, self.deadline)
    }

    fn show(&mut self, frame: &live::Frame) -> Result<(), String> {
        let bytes = frame.checked()?;
        let at = self.start.elapsed();
        set_feature(self.file, bytes, self.deadline).map_err(|e| e.to_string())?;
        self.sent += 1;
        // En modo continuo solo se registra el primero, para no llenar la consola.
        if self.verbose || self.sent == 1 {
            eprintln!(
                "\rTX USB Live {:>3} a los {} ms, {} ms de envío {:02X?}…",
                self.sent,
                at.as_millis(),
                (self.start.elapsed() - at).as_millis(),
                &bytes[..11]
            );
        }
        self.deadline
            .renew(LIVE_DEADLINE)
            .map_err(|e| e.to_string())
    }

    fn pause(&mut self, duration: Duration) -> Result<(), String> {
        self.deadline.pause(duration).map_err(|e| e.to_string())
    }

    fn clock(&self) -> Duration {
        self.start.elapsed()
    }

    fn stop_requested(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }
}

fn ask(
    file: &mut File,
    route: Route,
    req: Request,
    deadline: &Deadline,
) -> Result<Vec<u8>, String> {
    if matches!(
        req,
        Request::RadioIdentity | Request::RadioProfile | Request::UsbProfile
    ) {
        // Pausa entre consultas, sin reintentos.
        eprintln!("Pausa de 1 s antes de {req:?}.");
        deadline
            .pause(Duration::from_secs(1))
            .map_err(|e| e.to_string())?;
    }
    exchange(file, route, req, deadline).map_err(|e| e.to_string())
}

/// Ejecuta el trabajo en un hilo privado con un único handle, plazo y cancelación.
fn supervised<T: Send + 'static>(
    d: Device,
    route: Route,
    limit: Duration,
    work: impl FnOnce(&mut File, &Deadline) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let lock = single_session()?;
    let (tx, rx) = mpsc::sync_channel(1);
    let deadline = Arc::new(Deadline::new(limit));
    let worker_deadline = Arc::clone(&deadline);
    let worker = thread::spawn(move || {
        let _lock = lock;
        let result = windows::open_verified(&d, route)
            .map_err(|e| e.to_string())
            .and_then(|mut file| work(&mut file, &worker_deadline));
        let _ = tx.send(result);
    });
    let received = loop {
        match rx.recv_timeout(deadline.remaining()) {
            // El plazo se renovó mientras se esperaba.
            Err(mpsc::RecvTimeoutError::Timeout) if !deadline.remaining().is_zero() => (),
            other => break other,
        }
    };
    match received {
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

fn set_feature(file: &File, bytes: &[u8], deadline: &Deadline) -> io::Result<()> {
    deadline.check()?;
    // SAFETY: colección con Feature 520 e ID 06 ya verificada. Búfer inmutable
    // construido por una consulta cerrada o por Frame, válido durante la llamada.
    if !unsafe {
        HidD_SetFeature(
            file.as_raw_handle(),
            bytes.as_ptr().cast(),
            bytes.len() as u32,
        )
    } {
        return Err(io::Error::last_os_error());
    }
    Ok(())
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
        Request::UsbIdentity | Request::UsbProfile => {
            let handle = file.as_raw_handle();
            eprintln!("TX USB Feature {:02X?} + 512 ceros", &frame[..8]);
            set_feature(file, frame, deadline)?;
            deadline.pause(Duration::from_millis(50))?;
            let mut reply = vec![0u8; 520];
            reply[0] = 6;
            deadline.check()?;
            // SAFETY: buffer nuevo, ID en el primer byte y tamaño del descriptor.
            if !unsafe { HidD_GetFeature(handle, reply.as_mut_ptr().cast(), reply.len() as u32) } {
                return Err(io::Error::last_os_error());
            }
            let shown = if req == Request::UsbIdentity { 14 } else { 8 };
            eprintln!(
                "RX USB Feature [0..{shown}] {:02X?} (resto omitido)",
                &reply[..shown]
            );
            Ok(reply)
        }
        Request::Link | Request::RadioIdentity | Request::RadioProfile => {
            let packets = if req == Request::RadioProfile {
                crate::profile::PACKETS
            } else {
                1
            };
            if req == Request::RadioProfile {
                deadline.check()?;
                // SAFETY: solo la cola de entrada de esta colección de fabricante
                // ya verificada, exclusiva y con identidad BA en la misma sesión.
                if !unsafe { HidD_FlushQueue(file.as_raw_handle()) } {
                    return Err(io::Error::last_os_error());
                }
            }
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
            let mut received = Vec::with_capacity(20 * packets);
            for _ in 0..packets + 7 {
                deadline.check()?;
                let mut reply = [0u8; 20];
                if file.read(&mut reply)? != reply.len() {
                    return Err(io::Error::other("Entrada HID incompleta."));
                }
                if reply[0] == 0x13 && reply[1] != frame[1] && matches!(reply[1], 7 | 10) {
                    eprintln!("RX 2.4G notificación ajena omitida ({:02X})", reply[1]);
                    continue;
                }
                if req == Request::RadioProfile {
                    eprintln!(
                        "RX 2.4G cabecera {:02X?} suma {:02X}",
                        &reply[..5],
                        reply[19]
                    );
                    if reply[..3] != [0x13, 0x44, 10] {
                        return Err(io::Error::other("Respuesta de perfil ajena o rechazada."));
                    }
                } else {
                    eprintln!("RX 2.4G Input {reply:02X?}");
                }
                received.extend_from_slice(&reply);
                if received.len() == packets * 20 {
                    return Ok(received);
                }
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
        let active = Deadline::new(DEADLINE);
        assert!(active.check().is_ok());
        assert!(active.pause(DEADLINE).is_err());
        active.cancelled.store(true, Ordering::Release);
        assert!(active.check().is_err());
        assert!(active.pause(Duration::ZERO).is_err());
        assert!(active.renew(DEADLINE).is_err());
        let expired = Deadline::new(Duration::ZERO);
        assert!(expired.check().is_err());
        assert!(expired.renew(DEADLINE).is_err());
        assert!(expired.check().is_err());
    }

    #[test]
    fn accepted_frames_renew_only_a_live_session() {
        let session = Deadline::new(DEADLINE);
        assert!(session.remaining() <= DEADLINE);
        session.renew(LIVE_DEADLINE).unwrap();
        assert!(session.remaining() > DEADLINE);
        assert!(session.pause(Duration::ZERO).is_ok());
    }
}
