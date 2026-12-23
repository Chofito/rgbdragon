//! Mezcla el espectro, la portada y las teclas pulsadas en un color por zona.
use crate::audio;
use crate::cover::Grid;
use crate::keys::{COLUMNS, KEYS, ROWS};
use crate::lighting::Pixels;
use crate::spectrum::{BARS, Levels};
use std::time::Duration;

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
}

/// Tiempo a pleno color y tiempo total hasta apagarse. El primero también cubre la
/// espera de Windows antes de repetir una tecla mantenida.
const HOLD: Duration = Duration::from_millis(500);
const FADE: Duration = Duration::from_secs(2);
/// Brillo de la portada donde no llega el espectro. Parece poco, pero el ojo lo ve
/// bastante más claro, y con más las barras no destacan.
const DIM: f32 = 0.05;
/// Avance por cuadro hacia la portada nueva.
const BLEND: f32 = 0.2;

type Rgb = [f32; 3];

fn mix(from: Rgb, to: Rgb, amount: f32) -> Rgb {
    std::array::from_fn(|i| from[i] + (to[i] - from[i]) * amount)
}

fn hue(degrees: f32) -> Rgb {
    [5.0, 3.0, 1.0].map(|n| {
        let k = (n + degrees / 60.0) % 6.0;
        255.0 * (1.0 - k.min(4.0 - k).clamp(0.0, 1.0))
    })
}

#[derive(Clone, Copy)]
struct Press {
    color: Rgb,
    at: Duration,
    down: bool,
}

pub struct Mixer {
    mode: Mode,
    presses: [Option<Press>; 96],
    colors: [Rgb; COLUMNS * ROWS],
    angle: f32,
    seed: u32,
}

/// Los colores del espectro, de azul en la fila inferior a rojo en la de Esc.
fn heights() -> [Rgb; COLUMNS * ROWS] {
    std::array::from_fn(|i| {
        let height = (ROWS - 1 - i / COLUMNS) as f32 / (ROWS - 1) as f32;
        audio::gradient(height).map(f32::from)
    })
}

impl Mixer {
    pub fn new(mode: Mode, seed: u32) -> Self {
        Self {
            mode,
            presses: [None; 96],
            colors: heights(),
            angle: 0.0,
            seed: seed | 1,
        }
    }

    /// Un tono al azar, siempre alejado del anterior para que se note el cambio.
    fn next_color(&mut self) -> Rgb {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        self.angle = (self.angle + 70.0 + (self.seed % 221) as f32) % 360.0;
        hue(self.angle)
    }

    pub fn key(&mut self, slot: usize, down: bool, now: Duration) {
        if !down {
            if let Some(press) = &mut self.presses[slot] {
                press.down = false;
            }
            return;
        }
        // La repetición automática de una tecla mantenida conserva su color.
        let color = match self.presses[slot] {
            Some(press) if press.down => press.color,
            _ => self.next_color(),
        };
        self.presses[slot] = Some(Press {
            color,
            at: now,
            down: true,
        });
    }

    pub fn frame(&mut self, levels: &Levels, cover: Option<&Grid>, now: Duration) -> Pixels {
        let cover = cover.filter(|_| self.mode == Mode::Cover);
        let target = match cover {
            Some(grid) => grid.map(|c| c.map(f32::from)),
            None => heights(),
        };
        for (color, target) in self.colors.iter_mut().zip(target) {
            *color = mix(*color, target, BLEND);
        }
        let floor = if cover.is_some() { DIM } else { 0.0 };
        let mut pixels = [[0; 3]; 96];
        for key in &KEYS {
            // Cuánto llena la barra esta fila, contando desde abajo.
            let level = levels[key.column * BARS / COLUMNS];
            let lit = level * ROWS as f32 - (ROWS - 1 - key.row) as f32;
            let brightness = floor + (1.0 - floor) * lit.clamp(0.0, 1.0).powi(2);
            let mut color = self.colors[key.row * COLUMNS + key.column].map(|c| c * brightness);
            if let Some(press) = self.presses[key.slot] {
                let age = now.saturating_sub(press.at);
                if age >= FADE {
                    // Si se perdió el aviso de tecla suelta, la siguiente pulsación es nueva.
                    self.presses[key.slot] = None;
                } else {
                    let left = (FADE - age).as_secs_f32() / (FADE - HOLD).as_secs_f32();
                    color = mix(color, press.color, left.min(1.0).powi(2));
                }
            }
            pixels[key.slot] = color.map(|c| c.round() as u8);
        }
        pixels
    }
}

#[cfg(windows)]
pub use sources::{Sources, preview};

#[cfg(windows)]
mod sources {
    use super::{Mixer, Mode};
    use crate::cover::{self, Grid};
    use crate::keys::{COLUMNS, KEYS, ROWS};
    use crate::lighting::Pixels;
    use crate::spectrum::{self, Levels};
    use crate::typing;
    use std::fmt::Write as _;
    use std::sync::mpsc::{self, Receiver};
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::{Duration, Instant, SystemTime};

    /// Cada origen vive en su hilo, así una consulta lenta no detiene los cuadros.
    pub struct Sources {
        mixer: Mixer,
        start: Instant,
        levels: Arc<Mutex<Option<Levels>>>,
        cover: Arc<Mutex<Option<Grid>>>,
        typing: Option<Receiver<typing::Event>>,
    }

    impl Sources {
        /// Solo escucha las teclas si se pide. La vista previa no lo hace.
        pub fn start(mode: Mode, with_typing: bool) -> Self {
            let levels = Arc::new(Mutex::new(None));
            let cover = Arc::new(Mutex::new(None));
            let weak = Arc::downgrade(&levels);
            thread::spawn(move || spectrum::listen(weak));
            if mode == Mode::Cover {
                let weak = Arc::downgrade(&cover);
                thread::spawn(move || cover::watch(weak));
            }
            let typing = with_typing.then(|| {
                let (tx, rx) = mpsc::channel();
                thread::spawn(move || {
                    if let Err(e) = typing::listen(tx) {
                        eprintln!("\nSin luz al pulsar teclas. {e}");
                    }
                });
                rx
            });
            let seed = SystemTime::UNIX_EPOCH
                .elapsed()
                .map_or(1, |t| t.subsec_nanos());
            Self {
                mixer: Mixer::new(mode, seed),
                start: Instant::now(),
                levels,
                cover,
                typing,
            }
        }

        pub fn frame(&mut self) -> (Pixels, String) {
            let now = self.start.elapsed();
            for event in self.typing.iter().flat_map(|rx| rx.try_iter()) {
                self.mixer.key(event.slot, event.down, now);
            }
            let levels = self.levels.lock().ok().and_then(|x| *x);
            let cover = self.cover.lock().ok().and_then(|x| *x);
            let status = format!(
                "audio {}  portada {}",
                if levels.is_some() {
                    "sí        "
                } else {
                    "conectando"
                },
                if cover.is_some() { "sí" } else { "no" },
            );
            let pixels = self
                .mixer
                .frame(&levels.unwrap_or_default(), cover.as_ref(), now);
            (pixels, status)
        }
    }

    /// Dibuja el teclado en la consola. Las pulsaciones son simuladas.
    pub fn preview(mode: Mode) {
        println!("SIMULACIÓN · sin abrir el teclado ni leer tus teclas · pulsaciones ficticias");
        let mut sources = Sources::start(mode, false);
        for tick in 0..150usize {
            let now = sources.start.elapsed();
            if tick % 4 == 0 {
                let slot = KEYS[tick * 7 % KEYS.len()].slot;
                sources.mixer.key(slot, true, now);
                sources.mixer.key(slot, false, now);
            }
            let (pixels, status) = sources.frame();
            let mut screen = String::new();
            for row in 0..ROWS {
                for column in 0..COLUMNS {
                    let key = KEYS.iter().find(|k| (k.row, k.column) == (row, column));
                    let [r, g, b] = key.map_or([0; 3], |k| pixels[k.slot]);
                    let _ = write!(screen, "\x1b[48;2;{r};{g};{b}m   ");
                }
                screen.push_str("\x1b[0m\n");
            }
            if tick > 0 {
                print!("\x1b[{}A", ROWS + 1);
            }
            println!("{screen}{status}  ");
            thread::sleep(Duration::from_millis(100));
        }
        println!("0 informes enviados.");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SILENCE: Levels = [0.0; BARS];

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn slot_at(row: usize, column: usize) -> usize {
        KEYS.iter()
            .find(|k| (k.row, k.column) == (row, column))
            .unwrap()
            .slot
    }

    #[test]
    fn bars_fill_from_the_bottom_with_bass_on_the_left() {
        let mut mixer = Mixer::new(Mode::Spectrum, 1);
        assert_eq!(mixer.frame(&SILENCE, None, ms(0)), [[0; 3]; 96]);

        let mut levels = SILENCE;
        levels[0] = 1.0;
        levels[1] = 4.0 / ROWS as f32;
        let pixels = mixer.frame(&levels, None, ms(100));
        assert_eq!(pixels[slot_at(5, 0)], [0, 0, 255]); // Ctrl
        assert_eq!(pixels[slot_at(0, 0)], [255, 0, 0]); // Esc
        // La segunda barra ocupa dos columnas y llega justo a la fila de la Y.
        for column in [2, 3] {
            assert_ne!(pixels[slot_at(2, column)], [0; 3]);
            assert_eq!(pixels[slot_at(1, column)], [0; 3]);
        }
        assert_eq!(pixels[slot_at(5, 15)], [0; 3]);
    }

    #[test]
    fn cover_stays_dim_and_music_raises_it() {
        let mut mixer = Mixer::new(Mode::Cover, 1);
        let cover = [[200, 100, 0]; COLUMNS * ROWS];
        for _ in 0..60 {
            mixer.frame(&SILENCE, Some(&cover), ms(0));
        }
        let quiet = mixer.frame(&SILENCE, Some(&cover), ms(0))[slot_at(2, 4)];
        assert_eq!(quiet, [10, 5, 0]);
        let loud = mixer.frame(&[1.0; BARS], Some(&cover), ms(0))[slot_at(2, 4)];
        assert_eq!(loud, [200, 100, 0]);
    }

    #[test]
    fn a_press_shines_then_fades_in_two_seconds() {
        let mut mixer = Mixer::new(Mode::Spectrum, 7);
        mixer.key(9, true, ms(0));
        mixer.key(9, false, ms(50));
        let light = |mixer: &mut Mixer, t| {
            let [r, g, b] = mixer.frame(&SILENCE, None, ms(t))[9];
            r.max(g).max(b)
        };
        assert_eq!(light(&mut mixer, 100), 255);
        let halfway = light(&mut mixer, 1250);
        assert!((60..70).contains(&halfway), "{halfway}");
        assert!(light(&mut mixer, 1900) < 5);
        assert_eq!(light(&mut mixer, 2000), 0);
        assert!(mixer.presses[9].is_none());
    }

    #[test]
    fn repeated_presses_change_color_but_a_held_key_does_not() {
        let mut mixer = Mixer::new(Mode::Spectrum, 7);
        mixer.key(9, true, ms(0));
        let first = mixer.frame(&SILENCE, None, ms(0))[9];
        for t in (500..5000).step_by(33) {
            mixer.key(9, true, ms(t));
            assert_eq!(mixer.frame(&SILENCE, None, ms(t))[9], first);
        }
        let mut last = first;
        for t in (5000..6000).step_by(100) {
            mixer.key(9, false, ms(t));
            mixer.key(9, true, ms(t));
            let next = mixer.frame(&SILENCE, None, ms(t))[9];
            assert_ne!(next, last);
            last = next;
        }
    }

    #[test]
    fn hues_are_pure_colors() {
        assert_eq!(hue(0.0), [255.0, 0.0, 0.0]);
        assert_eq!(hue(120.0), [0.0, 255.0, 0.0]);
        assert_eq!(hue(240.0), [0.0, 0.0, 255.0]);
        assert_eq!(hue(60.0), [255.0, 255.0, 0.0]);
    }
}
