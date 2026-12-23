//! Avisa de qué zona encender al pulsar una tecla del K673.
//! Usa Raw Input, que entrega una copia del evento. No puede retrasar ni bloquear la
//! escritura, a diferencia de un gancho global. No se guarda ni se muestra qué se escribe.
use crate::control::Control;
use crate::keys;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use windows::Win32::Devices::HumanInterfaceDevice::{
    HID_USAGE_GENERIC_KEYBOARD, HID_USAGE_PAGE_GENERIC,
};
use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::UI::Input::{
    GetRawInputData, GetRawInputDeviceInfoW, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER,
    RID_INPUT, RIDEV_INPUTSINK, RIDEV_REMOVE, RIDI_DEVICENAME, RIM_TYPEKEYBOARD,
    RegisterRawInputDevices,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, DispatchMessageW, GetMessageW, HWND_MESSAGE, MSG, SetTimer,
    WINDOW_EX_STYLE, WINDOW_STYLE, WM_INPUT,
};
use windows::core::{Result as WinResult, w};

const BREAK: u16 = 1;
const E0: u16 = 2;
const E1: u16 = 4;

pub struct Event {
    pub slot: usize,
    pub down: bool,
}

/// Solo cuenta el teclado que recibe los colores, no otros conectados al equipo.
fn is_k673(name: &str) -> bool {
    name.to_uppercase().contains("VID_258A&PID_010C")
}

fn device_name(device: HANDLE) -> String {
    let mut name = [0u16; 512];
    let mut size = name.len() as u32;
    // SAFETY: size indica la capacidad de name en caracteres.
    let copied = unsafe {
        GetRawInputDeviceInfoW(
            device,
            RIDI_DEVICENAME,
            Some(name.as_mut_ptr().cast()),
            &mut size,
        )
    };
    match copied {
        u32::MAX => String::new(),
        n => String::from_utf16_lossy(&name[..(n as usize).min(name.len())]),
    }
}

fn event(make: u16, flags: u16) -> Option<Event> {
    if flags & E1 != 0 {
        return None;
    }
    Some(Event {
        slot: keys::slot(make, flags & E0 != 0)?,
        down: flags & BREAK == 0,
    })
}

/// Escucha en un hilo propio que es el único dueño de la suscripción. Ninguna función
/// espera, porque quien la usa no puede dejar de enviar color. Termina al soltarlo o al
/// acabar la sesión, lo que ocurra antes.
pub struct Listener {
    events: Receiver<Result<Event, String>>,
    wanted: Arc<AtomicBool>,
}

impl Listener {
    pub fn start(control: Arc<Control>) -> Self {
        let (sender, events) = mpsc::channel();
        let wanted = Arc::new(AtomicBool::new(false));
        let weak = Arc::downgrade(&wanted);
        thread::spawn(move || {
            // La suscripción es única en todo el programa: espera a que acabe la anterior.
            let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
            let wanted = || {
                let wanted = weak.upgrade()?.load(Ordering::Relaxed);
                (!control.ended()).then_some(wanted)
            };
            if let Err(e) = listen(wanted, &sender) {
                let _ = sender.send(Err(e.to_string()));
            }
        });
        Self { events, wanted }
    }

    /// Mientras no se piden teclas, Windows no entrega ninguna a este programa.
    pub fn want(&self, wanted: bool) {
        self.wanted.store(wanted, Ordering::Relaxed);
    }

    pub fn events(&self) -> impl Iterator<Item = Result<Event, String>> + '_ {
        self.events.try_iter()
    }
}

static TURN: Mutex<()> = Mutex::new(());
/// Cada cuánto se revisa si las teclas siguen haciendo falta, aunque nadie escriba.
const CHECK_MS: u32 = 100;

struct Hidden {
    window: HWND,
    subscribed: bool,
}

impl Hidden {
    /// Ventana de mensajes invisible.
    fn open() -> WinResult<Self> {
        // SAFETY: clase STATIC de Windows, sin padre visible ni parámetros propios.
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                None,
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                None,
                None,
                None,
            )
        }
        .map(|window| Self {
            window,
            subscribed: false,
        })
    }

    /// Pide a Windows copia de los eventos de teclado, o deja de recibirlos.
    fn subscribe(&mut self, on: bool) -> WinResult<()> {
        if on == self.subscribed {
            return Ok(());
        }
        let request = RAWINPUTDEVICE {
            usUsagePage: HID_USAGE_PAGE_GENERIC,
            usUsage: HID_USAGE_GENERIC_KEYBOARD,
            dwFlags: if on { RIDEV_INPUTSINK } else { RIDEV_REMOVE },
            // Windows exige una ventana nula al retirarla.
            hwndTarget: if on { self.window } else { HWND::default() },
        };
        // SAFETY: la ventana pertenece a este hilo y la estructura vive durante la llamada.
        unsafe { RegisterRawInputDevices(&[request], size_of::<RAWINPUTDEVICE>() as u32) }?;
        self.subscribed = on;
        Ok(())
    }
}

impl Drop for Hidden {
    fn drop(&mut self) {
        let _ = self.subscribe(false);
        // SAFETY: ventana de este hilo. Su temporizador desaparece con ella.
        let _ = unsafe { DestroyWindow(self.window) };
    }
}

/// Atiende mensajes hasta que `wanted` devuelve `None`.
fn listen(
    wanted: impl Fn() -> Option<bool>,
    events: &Sender<Result<Event, String>>,
) -> WinResult<()> {
    let mut window = Hidden::open()?;
    // SAFETY: temporizador de una ventana propia, sin función asociada.
    if unsafe { SetTimer(window.window, 1, CHECK_MS, None) } == 0 {
        return Err(windows::core::Error::from_win32());
    }
    let mut known: HashMap<isize, bool> = HashMap::new();
    let mut message = MSG::default();
    while let Some(want) = wanted() {
        window.subscribe(want)?;
        // SAFETY: mensajes de la ventana de este hilo. El temporizador garantiza que
        // la espera sea corta.
        if unsafe { GetMessageW(&mut message, None, 0, 0) }.0 <= 0 {
            break;
        }
        if message.message == WM_INPUT
            && want
            && let Some(event) = read(&message, &mut known)
        {
            let _ = events.send(Ok(event));
        }
        // SAFETY: mensaje recién recibido por este hilo.
        unsafe { DispatchMessageW(&message) };
    }
    Ok(())
}

fn read(message: &MSG, known: &mut HashMap<isize, bool>) -> Option<Event> {
    let mut input = RAWINPUT::default();
    let mut size = size_of::<RAWINPUT>() as u32;
    // SAFETY: el búfer y los tamaños siguen la documentación de Raw Input.
    let copied = unsafe {
        GetRawInputData(
            HRAWINPUT(message.lParam.0 as _),
            RID_INPUT,
            Some((&raw mut input).cast()),
            &mut size,
            size_of::<RAWINPUTHEADER>() as u32,
        )
    };
    let device = input.header.hDevice;
    if copied == u32::MAX
        || input.header.dwType != RIM_TYPEKEYBOARD.0
        || !*known
            .entry(device.0 as isize)
            .or_insert_with(|| is_k673(&device_name(device)))
    {
        return None;
    }
    // SAFETY: Windows indicó que los datos son de teclado.
    let key = unsafe { input.data.keyboard };
    event(key.MakeCode, key.Flags)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::RecvTimeoutError;
    use std::time::Duration;

    #[test]
    fn windows_accepts_the_subscription() {
        // No atiende mensajes, así que no lee ninguna tecla.
        let mut window = Hidden::open().unwrap();
        window.subscribe(true).unwrap();
        window.subscribe(false).unwrap();
    }

    #[test]
    fn the_listener_ends_on_its_own_without_anyone_typing() {
        // Nunca pide teclas, así que no lee ninguna.
        let closed = |events: &Receiver<_>| {
            matches!(
                events.recv_timeout(Duration::from_secs(5)),
                Err(RecvTimeoutError::Disconnected)
            )
        };
        let control: Arc<Control> = Arc::default();
        let Listener { events, wanted } = Listener::start(Arc::clone(&control));
        drop(wanted);
        assert!(closed(&events));

        // También si quien lo usa se queda atascado y no lo suelta.
        let stuck = Listener::start(Arc::clone(&control));
        control.end(None);
        assert!(closed(&stuck.events));
    }

    #[test]
    fn only_the_cabled_k673_counts() {
        assert!(is_k673(
            r"\\?\HID#VID_258A&PID_010C&MI_00#8&1&0&0000#{884b96c3}"
        ));
        assert!(is_k673(r"\\?\hid#vid_258a&pid_010c&mi_01&col04#8"));
        assert!(!is_k673(r"\\?\HID#VID_046D&PID_0893&MI_05#8"));
        assert!(!is_k673(""));
    }

    #[test]
    fn flags_tell_press_release_and_extended_keys() {
        let a = event(0x1e, 0).unwrap();
        assert!(a.down && a.slot == 9);
        assert!(!event(0x1e, BREAK).unwrap().down);
        assert_eq!(event(0x48, E0).unwrap().slot, 88);
        assert!(event(0x1d, E1).is_none());
        assert!(event(0x70, 0).is_none());
    }
}
