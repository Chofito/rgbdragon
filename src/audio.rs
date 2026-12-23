//! Lee el volumen maestro y el pico de la salida predeterminada de Windows.
//! No captura, guarda ni modifica audio. Solo se usan funciones de consulta.
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Posición del volumen de Windows, haya o no sonido.
    Volume,
    /// Intensidad de lo que suena, ponderada por el volumen.
    Level,
}

impl Mode {
    pub fn parse(text: &str) -> Result<Self, String> {
        match text {
            "volumen" => Ok(Self::Volume),
            "nivel" => Ok(Self::Level),
            _ => Err("Indica volumen o nivel.".into()),
        }
    }
}

/// Valores de 0 a 1. Con la salida silenciada, el volumen cuenta como cero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    pub volume: f32,
    pub peak: f32,
}

impl fmt::Display for Reading {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "volumen {:>3.0} %  pico {:>3.0} %",
            self.volume * 100.0,
            self.peak * 100.0
        )
    }
}

fn unit(x: f32) -> f32 {
    if x.is_finite() {
        x.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// 0 azul, 0,5 verde, 1 rojo.
pub fn gradient(x: f32) -> [u8; 3] {
    let x = unit(x) * 2.0;
    let byte = |v: f32| (v * 255.0).round() as u8;
    if x <= 1.0 {
        [0, byte(x), byte(1.0 - x)]
    } else {
        [byte(x - 1.0), byte(2.0 - x), 0]
    }
}

/// Sube al instante y baja poco a poco para que el nivel no parpadee.
pub struct Follower {
    mode: Mode,
    level: f32,
}

impl Follower {
    pub fn new(mode: Mode) -> Self {
        Self { mode, level: 0.0 }
    }

    pub fn color(&mut self, r: Reading) -> [u8; 3] {
        self.level = match self.mode {
            Mode::Volume => unit(r.volume),
            Mode::Level => (unit(r.volume) * unit(r.peak)).max(self.level * 0.75),
        };
        gradient(self.level)
    }
}

#[cfg(windows)]
pub use endpoint::{Com, Meter};

#[cfg(windows)]
mod endpoint {
    use super::Reading;
    use std::marker::PhantomData;
    use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
    use windows::Win32::Media::Audio::{
        IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender,
    };
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
    };

    /// COM iniciado en el hilo actual. Debe cerrarse después que sus interfaces.
    pub struct Com(PhantomData<*const ()>);

    impl Com {
        pub fn start() -> windows::core::Result<Self> {
            // SAFETY: cada inicio correcto se cierra una vez al soltar el valor, que no
            // puede cambiar de hilo.
            unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok()?;
            Ok(Self(PhantomData))
        }
    }

    impl Drop for Com {
        fn drop(&mut self) {
            // SAFETY: empareja la inicialización correcta de este mismo hilo.
            unsafe { CoUninitialize() }
        }
    }

    // El orden importa. Las interfaces se liberan antes de cerrar COM.
    pub struct Meter {
        volume: IAudioEndpointVolume,
        peak: IAudioMeterInformation,
        _com: Com,
    }

    impl Meter {
        pub fn open() -> Result<Self, String> {
            let fail = |e: windows::core::Error| format!("Salida de audio no disponible. {e}");
            let com = Com::start().map_err(fail)?;
            // SAFETY: las interfaces no salen de este hilo, porque Meter no es Send.
            unsafe {
                let devices: IMMDeviceEnumerator =
                    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(fail)?;
                let output = devices
                    .GetDefaultAudioEndpoint(eRender, eMultimedia)
                    .map_err(fail)?;
                Ok(Self {
                    volume: output.Activate(CLSCTX_ALL, None).map_err(fail)?,
                    peak: output.Activate(CLSCTX_ALL, None).map_err(fail)?,
                    _com: com,
                })
            }
        }

        pub fn read(&self) -> Result<Reading, String> {
            let fail = |e: windows::core::Error| format!("No se pudo leer el audio. {e}");
            // SAFETY: interfaces vivas, usadas en el hilo que las creó. Solo consultas.
            unsafe {
                let muted = self.volume.GetMute().map_err(fail)?.as_bool();
                let volume = self.volume.GetMasterVolumeLevelScalar().map_err(fail)?;
                Ok(Reading {
                    volume: if muted { 0.0 } else { volume },
                    peak: self.peak.GetPeakValue().map_err(fail)?,
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gradient_goes_blue_green_red_without_leaving_range() {
        assert_eq!(gradient(0.0), [0, 0, 255]);
        assert_eq!(gradient(0.25), [0, 128, 128]);
        assert_eq!(gradient(0.5), [0, 255, 0]);
        assert_eq!(gradient(0.75), [128, 128, 0]);
        assert_eq!(gradient(1.0), [255, 0, 0]);
        assert_eq!(gradient(-3.0), gradient(0.0));
        assert_eq!(gradient(7.0), gradient(1.0));
        assert_eq!(gradient(f32::NAN), gradient(0.0));
    }

    #[test]
    fn volume_ignores_sound_and_level_needs_both() {
        let silent = Reading {
            volume: 1.0,
            peak: 0.0,
        };
        let loud = Reading {
            volume: 1.0,
            peak: 1.0,
        };
        assert_eq!(Follower::new(Mode::Volume).color(silent), [255, 0, 0]);
        let mut level = Follower::new(Mode::Level);
        assert_eq!(level.color(silent), [0, 0, 255]);
        assert_eq!(level.color(loud), [255, 0, 0]);
        // Baja de forma gradual al volver el silencio.
        assert_eq!(level.color(silent), gradient(0.75));
        for _ in 0..40 {
            level.color(silent);
        }
        assert_eq!(level.color(silent), [0, 0, 255]);
    }
}
