//! Reparte en bandas lo que suena en la salida de Windows.
//! El sonido se analiza en RAM y se descarta. No se guarda ni sale de este proceso.
use crate::keys::COLUMNS;
use std::f32::consts::TAU;

const RATE: u32 = 48_000;
const WINDOW: usize = 4096;
const LOWEST: f32 = 40.0;
const HIGHEST: f32 = 14_000.0;
/// Diferencia en dB entre una columna vacía y una llena.
const RANGE: f32 = 30.0;
/// La música pierde energía hacia los agudos. Sin compensarla, la derecha apenas se movería.
const TILT: f32 = 1.2;
/// Por debajo de este nivel no se amplifica más, para no mostrar ruido.
const FLOOR: f32 = -55.0;

pub type Levels = [f32; COLUMNS];

/// Transformada rápida de Fourier, radix 2, en el sitio.
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let shift = usize::BITS - n.trailing_zeros();
    for i in 0..n {
        let j = i.reverse_bits() >> shift;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut size = 2;
    while size <= n {
        let half = size / 2;
        for k in 0..half {
            let (sin, cos) = (-TAU * k as f32 / size as f32).sin_cos();
            for a in (k..n).step_by(size) {
                let b = a + half;
                let (x, y) = (re[b] * cos - im[b] * sin, re[b] * sin + im[b] * cos);
                (re[b], im[b]) = (re[a] - x, im[a] - y);
                (re[a], im[a]) = (re[a] + x, im[a] + y);
            }
        }
        size *= 2;
    }
}

/// Primer componente de cada banda, en progresión geométrica. Las bandas no se solapan.
fn edge(band: usize) -> usize {
    let hz = LOWEST * (HIGHEST / LOWEST).powf(band as f32 / COLUMNS as f32);
    (hz * WINDOW as f32 / RATE as f32).round() as usize
}

pub struct Analyzer {
    recent: Vec<f32>,
    /// Nivel que llena una columna. Sigue a la música para que un volumen bajo también se vea.
    full: f32,
}

impl Analyzer {
    pub fn new() -> Self {
        Self {
            recent: vec![0.0; WINDOW],
            full: FLOOR,
        }
    }

    pub fn push(&mut self, samples: &[f32]) {
        self.recent.extend_from_slice(samples);
        let excess = self.recent.len() - WINDOW;
        self.recent.drain(..excess);
    }

    pub fn silence(&mut self) {
        self.recent.fill(0.0);
    }

    pub fn levels(&mut self) -> Levels {
        let mut re: Vec<f32> = self
            .recent
            .iter()
            .enumerate()
            .map(|(i, x)| x * (0.5 - 0.5 * (TAU * i as f32 / WINDOW as f32).cos()))
            .collect();
        let mut im = vec![0.0; WINDOW];
        fft(&mut re, &mut im);
        // Un seno a máxima amplitud queda cerca de 0 dB.
        let scale = (4.0 / WINDOW as f32).powi(2);
        let db: Levels = std::array::from_fn(|band| {
            let power: f32 = (edge(band)..edge(band + 1).max(edge(band) + 1))
                .map(|i| re[i] * re[i] + im[i] * im[i])
                .sum();
            10.0 * (power * scale).max(1e-12).log10() + TILT * band as f32
        });
        let loudest = db.iter().copied().fold(FLOOR, f32::max);
        self.full = loudest.max(self.full - 0.05);
        db.map(|x| (1.0 + (x - self.full) / RANGE).clamp(0.0, 1.0))
    }
}

#[cfg(windows)]
pub use loopback::listen;

#[cfg(windows)]
mod loopback {
    use super::{Analyzer, Levels, RATE};
    use crate::audio::Com;
    use std::sync::{Mutex, Weak};
    use std::thread;
    use std::time::Duration;
    use windows::Win32::Media::Audio::{
        AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
        AUDCLNT_STREAMFLAGS_LOOPBACK, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, IAudioCaptureClient,
        IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator, WAVEFORMATEX, eMultimedia, eRender,
    };
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
    use windows::core::Result;

    const TICK: Duration = Duration::from_millis(30);
    /// Descenso por análisis. Una columna llena se vacía en algo menos de un segundo.
    const FALL: f32 = 0.04;

    struct Loopback {
        devices: IMMDeviceEnumerator,
        id: String,
        client: IAudioClient,
        capture: IAudioCaptureClient,
    }

    fn default_id(devices: &IMMDeviceEnumerator) -> Result<String> {
        // SAFETY: la cadena la reserva Windows y se libera una vez, después de copiarla.
        unsafe {
            let id = devices
                .GetDefaultAudioEndpoint(eRender, eMultimedia)?
                .GetId()?;
            let text = id.to_string().unwrap_or_default();
            CoTaskMemFree(Some(id.0.cast()));
            Ok(text)
        }
    }

    impl Loopback {
        fn open() -> Result<Self> {
            let format = WAVEFORMATEX {
                wFormatTag: 3, // WAVE_FORMAT_IEEE_FLOAT
                nChannels: 1,
                nSamplesPerSec: RATE,
                nAvgBytesPerSec: RATE * 4,
                nBlockAlign: 4,
                wBitsPerSample: 32,
                cbSize: 0,
            };
            // SAFETY: COM está iniciado en este hilo y format vive durante la llamada.
            // Loopback solo lee la mezcla. No reproduce ni cambia nada.
            unsafe {
                let devices: IMMDeviceEnumerator =
                    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                let output = devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
                let client: IAudioClient = output.Activate(CLSCTX_ALL, None)?;
                client.Initialize(
                    AUDCLNT_SHAREMODE_SHARED,
                    AUDCLNT_STREAMFLAGS_LOOPBACK
                        | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
                        | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
                    10_000_000, // 1 s en unidades de 100 ns
                    0,
                    &format,
                    None,
                )?;
                let capture = client.GetService()?;
                client.Start()?;
                Ok(Self {
                    id: default_id(&devices)?,
                    devices,
                    client,
                    capture,
                })
            }
        }

        /// Entrega lo acumulado. Si no suena nada, Windows no produce paquetes.
        fn drain(&self, analyzer: &mut Analyzer) -> Result<bool> {
            let mut any = false;
            // SAFETY: cada búfer se lee entero antes de devolverlo, con el número de
            // muestras float de un canal que indica Windows.
            unsafe {
                while self.capture.GetNextPacketSize()? > 0 {
                    let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
                    self.capture
                        .GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                    // Windows puede responder con éxito y sin datos.
                    if data.is_null() || frames == 0 {
                        break;
                    }
                    if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
                        analyzer.push(&vec![0.0; frames as usize]);
                    } else {
                        analyzer.push(std::slice::from_raw_parts(data.cast(), frames as usize));
                    }
                    self.capture.ReleaseBuffer(frames)?;
                    any = true;
                }
            }
            Ok(any)
        }
    }

    impl Drop for Loopback {
        fn drop(&mut self) {
            // SAFETY: cliente vivo, iniciado en open.
            let _ = unsafe { self.client.Stop() };
        }
    }

    /// Escucha hasta que el destino deja de existir. `None` si no hay salida de audio.
    pub fn listen(levels: Weak<Mutex<Option<Levels>>>) {
        let Ok(_com) = Com::start() else { return };
        while levels.strong_count() > 0 {
            if let Ok(source) = Loopback::open() {
                // Termina al cerrar, al fallar o al cambiar de salida.
                let _ = follow(&source, &levels);
            }
            if let Some(shared) = levels.upgrade()
                && let Ok(mut shared) = shared.lock()
            {
                *shared = None;
            }
            thread::sleep(Duration::from_millis(500));
        }
    }

    fn follow(source: &Loopback, levels: &Weak<Mutex<Option<Levels>>>) -> Result<()> {
        let mut analyzer = Analyzer::new();
        let mut quiet = 0;
        for tick in 1u32.. {
            thread::sleep(TICK);
            quiet = if source.drain(&mut analyzer)? {
                0
            } else {
                quiet + 1
            };
            if quiet > 3 {
                analyzer.silence();
            }
            let fresh = analyzer.levels();
            let Some(shared) = levels.upgrade() else {
                break;
            };
            if let Ok(mut shared) = shared.lock() {
                let old = shared.unwrap_or_default();
                *shared = Some(std::array::from_fn(|i| fresh[i].max(old[i] - FALL)));
            }
            if tick.is_multiple_of(64) && default_id(&source.devices)? != source.id {
                break;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f32, amplitude: f32) -> Vec<f32> {
        (0..WINDOW)
            .map(|i| amplitude * (TAU * hz * i as f32 / RATE as f32).sin())
            .collect()
    }

    fn loudest(levels: &Levels) -> usize {
        (0..COLUMNS)
            .max_by(|&a, &b| levels[a].total_cmp(&levels[b]))
            .unwrap()
    }

    #[test]
    fn bands_are_ordered_and_never_empty() {
        for band in 0..COLUMNS {
            assert!(edge(band) < edge(band + 1), "{band}");
        }
        assert!(edge(0) > 0 && edge(COLUMNS) < WINDOW / 2);
    }

    #[test]
    fn low_notes_light_the_left_and_high_notes_the_right() {
        let mut previous = None;
        for hz in [50.0, 200.0, 1_000.0, 4_000.0, 12_000.0] {
            let mut analyzer = Analyzer::new();
            analyzer.push(&tone(hz, 0.5));
            let levels = analyzer.levels();
            let band = loudest(&levels);
            let bin = (hz * WINDOW as f32 / RATE as f32).round() as usize;
            assert!((edge(band)..edge(band + 1)).contains(&bin), "{hz}");
            assert!(previous < Some(band));
            assert!(levels[band] > 0.99);
            // Lejos de la nota no hay señal.
            assert_eq!(levels[(band + COLUMNS / 2) % COLUMNS], 0.0);
            previous = Some(band);
        }
    }

    #[test]
    fn quiet_music_is_visible_but_silence_and_noise_are_not() {
        let mut analyzer = Analyzer::new();
        analyzer.push(&tone(1_000.0, 0.01));
        assert!(analyzer.levels().iter().any(|&x| x > 0.99));
        analyzer.silence();
        assert_eq!(analyzer.levels(), [0.0; COLUMNS]);

        let mut analyzer = Analyzer::new();
        analyzer.push(&tone(1_000.0, 0.000_01));
        assert_eq!(analyzer.levels(), [0.0; COLUMNS]);
    }

    #[test]
    fn long_and_short_packets_keep_only_the_window() {
        let mut analyzer = Analyzer::new();
        analyzer.push(&vec![1.0; WINDOW * 3]);
        assert_eq!(analyzer.recent.len(), WINDOW);
        analyzer.push(&[2.0]);
        assert_eq!(analyzer.recent.len(), WINDOW);
        assert_eq!(analyzer.recent.last(), Some(&2.0));
    }
}
