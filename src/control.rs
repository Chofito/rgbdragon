//! Estado compartido entre quien maneja la app y el hilo que transmite.
use crate::lighting::Pixels;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

const NO_SOUND: &str = "Windows no entrega el sonido, así que las barras no se mueven. La portada y las teclas siguen funcionando. Si no conecta, apaga las luces y reinicia el equipo.";
/// Lo normal en las pruebas fueron entre 2 y 15 segundos.
const PATIENCE: Duration = Duration::from_secs(20);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Barras de graves a agudos, de azul abajo a rojo arriba.
    Spectrum,
    /// Colores principales de la portada por regiones, tenues hasta que llega el espectro.
    Cover,
}

impl Mode {
    pub fn parse(text: &str) -> Result<Self, String> {
        match text {
            "espectro" => Ok(Self::Spectrum),
            "portada" => Ok(Self::Cover),
            _ => Err("Indica espectro o portada.".into()),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Spectrum => "espectro",
            Self::Cover => "portada",
        }
    }
}

/// Se pueden cambiar con las luces encendidas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub mode: Mode,
    /// Enciende cada tecla que se pulsa. Si está apagado, no se leen las teclas.
    pub keys: bool,
    /// Deja la portada tenue donde no llegan las barras. Si está apagado, queda a oscuras.
    pub background: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: Mode::Cover,
            keys: true,
            background: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Off,
    /// Comprobando el teclado. Todavía no hay color.
    Starting,
    On,
    /// Volviendo al efecto normal. Aquí una tecla pulsada puede repetirse.
    Stopping,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub phase: Phase,
    /// Windows ya entrega el sonido.
    pub audio: bool,
    /// Hay una portada que mostrar.
    pub cover: bool,
    /// Último problema, listo para enseñar.
    pub message: Option<String>,
}

#[derive(Default)]
pub struct Control {
    settings: Mutex<Settings>,
    status: Mutex<Status>,
    lights: Mutex<Option<Pixels>>,
    stop: AtomicBool,
    ended: AtomicBool,
}

/// Los datos son simples y quedan enteros aunque falle un hilo.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Control {
    pub fn new(settings: Settings) -> Self {
        Self {
            settings: Mutex::new(settings),
            ..Self::default()
        }
    }

    pub fn settings(&self) -> Settings {
        *lock(&self.settings)
    }

    pub fn set_settings(&self, settings: Settings) {
        *lock(&self.settings) = settings;
    }

    pub fn status(&self) -> Status {
        lock(&self.status).clone()
    }

    /// Solo durante una sesión. Un hilo rezagado no altera el resultado final.
    pub fn update(&self, change: impl FnOnce(&mut Status)) {
        let mut status = lock(&self.status);
        if status.phase != Phase::Off {
            change(&mut status);
        }
    }

    /// Anota si llega el sonido. Avisa si Windows tarda demasiado y retira el aviso al llegar.
    pub fn sound(&self, connected: bool, waited: Duration) {
        self.update(|s| {
            s.audio = connected;
            if connected {
                s.message.take_if(|m| m == NO_SOUND);
            } else if waited >= PATIENCE && s.message.is_none() {
                s.message = Some(NO_SOUND.into());
            }
        });
    }

    /// Muestra un problema en cualquier momento.
    pub fn tell(&self, message: String) {
        lock(&self.status).message = Some(message);
    }

    /// El último cuadro que aceptó el teclado, para dibujarlo en pantalla.
    pub fn lights(&self) -> Option<Pixels> {
        *lock(&self.lights)
    }

    pub fn set_lights(&self, lights: Option<Pixels>) {
        *lock(&self.lights) = lights;
    }

    pub fn set_phase(&self, phase: Phase) {
        self.update(|s| s.phase = phase);
    }

    /// El cambio de fase es inmediato, para que quien pulsa vea la respuesta.
    pub fn request_stop(&self) {
        let mut status = lock(&self.status);
        self.stop.store(true, Ordering::Release);
        if matches!(status.phase, Phase::Starting | Phase::On) {
            status.phase = Phase::Stopping;
        }
    }

    pub fn stop_requested(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }

    /// Pasa a encendido. Devuelve falso si ya se pidió parar.
    pub fn start(&self) -> bool {
        let mut status = lock(&self.status);
        if self.stop_requested() {
            return false;
        }
        if status.phase == Phase::Starting {
            status.phase = Phase::On;
        }
        true
    }

    /// Prepara una sesión nueva. Devuelve falso si ya hay una en marcha.
    pub fn begin(&self) -> bool {
        let mut status = lock(&self.status);
        if status.phase != Phase::Off {
            return false;
        }
        *status = Status {
            phase: Phase::Starting,
            ..Status::default()
        };
        self.stop.store(false, Ordering::Release);
        self.ended.store(false, Ordering::Release);
        true
    }

    /// Sin mensaje nuevo conserva el que hubiera, para que dé tiempo a leerlo.
    pub fn end(&self, message: Option<String>) {
        let mut status = lock(&self.status);
        self.ended.store(true, Ordering::Release);
        *status = Status {
            message: message.or_else(|| status.message.take()),
            ..Status::default()
        };
    }

    /// La sesión acabó, aunque el hilo que transmitía siga atascado en Windows.
    pub fn ended(&self) -> bool {
        self.ended.load(Ordering::Acquire)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_starts_once_and_forgets_the_previous_stop() {
        let control = Control::default();
        control.request_stop();
        assert_eq!(control.status().phase, Phase::Off);
        assert!(control.begin());
        assert!(!control.stop_requested() && !control.ended());
        assert!(!control.begin());
        control.update(|s| s.audio = true);
        control.end(Some("motivo".into()));
        let status = control.status();
        assert_eq!((status.phase, status.audio), (Phase::Off, false));
        assert_eq!(status.message.as_deref(), Some("motivo"));
        assert!(control.ended());
        assert!(control.begin());
        assert_eq!(control.status().message, None);
        assert!(!control.ended());
        assert!(control.start());
        assert_eq!(control.status().phase, Phase::On);
        control.request_stop();
        assert_eq!(control.status().phase, Phase::Stopping);
        assert!(!control.start());
        assert_eq!(control.status().phase, Phase::Stopping);

        // Un hilo que termina tarde no reabre la sesión ni borra el motivo.
        control.end(Some("plazo".into()));
        control.set_phase(Phase::Stopping);
        control.update(|s| s.audio = true);
        let status = control.status();
        assert_eq!((status.phase, status.audio), (Phase::Off, false));
        assert_eq!(status.message.as_deref(), Some("plazo"));
    }

    #[test]
    fn a_long_wait_for_sound_is_announced_until_it_arrives() {
        let control = Control::default();
        let message = || control.status().message;
        assert!(control.begin());
        control.sound(false, Duration::from_secs(19));
        assert_eq!(message(), None);
        control.sound(false, PATIENCE);
        assert_eq!(message().as_deref(), Some(NO_SOUND));
        control.sound(true, Duration::ZERO);
        assert_eq!(message(), None);
        assert!(control.status().audio);

        // No pisa ni borra otro aviso.
        control.tell("otro".into());
        control.sound(false, PATIENCE);
        control.sound(true, Duration::ZERO);
        assert_eq!(message().as_deref(), Some("otro"));
    }

    #[test]
    fn a_clean_end_keeps_an_unread_message() {
        let control = Control::default();
        assert!(control.begin());
        control.tell("no se guardó".into());
        control.end(None);
        let status = control.status();
        assert_eq!(status.phase, Phase::Off);
        assert_eq!(status.message.as_deref(), Some("no se guardó"));
    }
}
