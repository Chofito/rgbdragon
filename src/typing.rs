//! Avisa de qué zona encender al pulsar una tecla del K673.
//! Usa Raw Input, que entrega una copia del evento. No puede retrasar ni bloquear la
//! escritura, a diferencia de un gancho global. No se guarda ni se muestra qué se escribe.
use crate::keys;
use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use windows::Win32::Devices::HumanInterfaceDevice::{
    HID_USAGE_GENERIC_KEYBOARD, HID_USAGE_PAGE_GENERIC,
};
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::{
    GetRawInputData, GetRawInputDeviceInfoW, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER,
    RID_INPUT, RIDEV_INPUTSINK, RIDEV_REMOVE, RIDI_DEVICENAME, RIM_TYPEKEYBOARD,
    RegisterRawInputDevices,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, DispatchMessageW, GetMessageW, HWND_MESSAGE, MSG,
    PostThreadMessageW, WINDOW_EX_STYLE, WINDOW_STYLE, WM_INPUT, WM_QUIT,
};
use windows::core::w;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;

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

/// Escucha mientras existe. Al soltarlo, Windows deja de entregar teclas a este programa.
pub struct Listener {
    events: Receiver<Event>,
    thread: Option<JoinHandle<()>>,
    id: u32,
}

impl Listener {
    pub fn start() -> Result<Self, String> {
        let (sender, events) = mpsc::channel();
        let (ready, started) = mpsc::channel();
        let thread = thread::spawn(move || match subscribe() {
            Ok(window) => {
                // SAFETY: solo consulta el identificador del hilo actual.
                let _ = ready.send(Ok(unsafe { GetCurrentThreadId() }));
                listen(&sender);
                unsubscribe(window);
            }
            Err(e) => {
                let _ = ready.send(Err(e.to_string()));
            }
        });
        let id = started
            .recv()
            .map_err(|_| "No se pudo escuchar el teclado.")??;
        Ok(Self {
            events,
            thread: Some(thread),
            id,
        })
    }

    pub fn events(&self) -> impl Iterator<Item = Event> + '_ {
        self.events.try_iter()
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        // SAFETY: el hilo ya tiene cola de mensajes, porque creó su ventana antes de avisar.
        let sent = unsafe { PostThreadMessageW(self.id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        // Sin el aviso, esperar podría bloquear. El hilo acaba con la siguiente tecla.
        if sent.is_ok()
            && let Some(thread) = self.thread.take()
        {
            let _ = thread.join();
        }
    }
}

/// Crea una ventana de mensajes invisible y pide a Windows copia de los eventos de teclado.
fn subscribe() -> windows::core::Result<HWND> {
    // SAFETY: la ventana pertenece a este hilo y la estructura vive durante la llamada.
    unsafe {
        let window = CreateWindowExW(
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
        )?;
        RegisterRawInputDevices(
            &[RAWINPUTDEVICE {
                usUsagePage: HID_USAGE_PAGE_GENERIC,
                usUsage: HID_USAGE_GENERIC_KEYBOARD,
                dwFlags: RIDEV_INPUTSINK,
                hwndTarget: window,
            }],
            size_of::<RAWINPUTDEVICE>() as u32,
        )?;
        Ok(window)
    }
}

fn unsubscribe(window: HWND) {
    // SAFETY: retira la suscripción de este proceso y la ventana de este hilo. Windows
    // exige una ventana nula al retirarla.
    unsafe {
        let _ = RegisterRawInputDevices(
            &[RAWINPUTDEVICE {
                usUsagePage: HID_USAGE_PAGE_GENERIC,
                usUsage: HID_USAGE_GENERIC_KEYBOARD,
                dwFlags: RIDEV_REMOVE,
                hwndTarget: HWND::default(),
            }],
            size_of::<RAWINPUTDEVICE>() as u32,
        );
        let _ = DestroyWindow(window);
    }
}

/// Bloquea su hilo hasta recibir WM_QUIT o hasta que nadie lea los avisos.
fn listen(events: &Sender<Event>) {
    let mut known: HashMap<isize, bool> = HashMap::new();
    // SAFETY: mensajes de la ventana de este hilo. Los búferes y tamaños siguen la
    // documentación de Raw Input y viven durante cada llamada.
    unsafe {
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            if message.message == WM_INPUT {
                let mut input = RAWINPUT::default();
                let mut size = size_of::<RAWINPUT>() as u32;
                let copied = GetRawInputData(
                    HRAWINPUT(message.lParam.0 as _),
                    RID_INPUT,
                    Some((&raw mut input).cast()),
                    &mut size,
                    size_of::<RAWINPUTHEADER>() as u32,
                );
                let device = input.header.hDevice;
                if copied != u32::MAX
                    && input.header.dwType == RIM_TYPEKEYBOARD.0
                    && *known
                        .entry(device.0 as isize)
                        .or_insert_with(|| is_k673(&device_name(device)))
                {
                    let key = input.data.keyboard;
                    if let Some(event) = event(key.MakeCode, key.Flags)
                        && events.send(event).is_err()
                    {
                        break;
                    }
                }
            }
            DispatchMessageW(&message);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_accepts_the_subscription() {
        // No atiende mensajes, así que no lee ninguna tecla.
        unsubscribe(subscribe().unwrap());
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
