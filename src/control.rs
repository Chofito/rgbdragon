//! Estado compartido entre quien maneja la app y el hilo que transmite.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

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
    stop: AtomicBool,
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

    pub fn update(&self, change: impl FnOnce(&mut Status)) {
        change(&mut lock(&self.status));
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
        true
    }

    pub fn end(&self, message: Option<String>) {
        *lock(&self.status) = Status {
            message,
            ..Status::default()
        };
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
        assert!(!control.stop_requested());
        assert!(!control.begin());
        control.update(|s| s.audio = true);
        control.end(Some("motivo".into()));
        let status = control.status();
        assert_eq!((status.phase, status.audio), (Phase::Off, false));
        assert_eq!(status.message.as_deref(), Some("motivo"));
        assert!(control.begin());
        assert_eq!(control.status().message, None);
        control.request_stop();
        assert_eq!(control.status().phase, Phase::Stopping);
    }
}
