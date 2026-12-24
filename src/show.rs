//! Mezcla el espectro, la portada y las teclas pulsadas en un color por zona.
use crate::audio;
use crate::control::{Mode, Settings};
use crate::cover::Grid;
use crate::keys::{COLUMNS, KEYS, ROWS};
use crate::lighting::Pixels;
use crate::spectrum::{BARS, Levels};
use std::time::{Duration, Instant};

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
    pub fn new(seed: u32) -> Self {
        Self {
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

    pub fn frame(
        &mut self,
        settings: Settings,
        levels: &Levels,
        cover: Option<&Grid>,
        now: Duration,
    ) -> Pixels {
        let cover = cover.filter(|_| settings.mode == Mode::Cover);
        if !settings.keys {
            self.presses = [None; 96];
        }
        let target = match cover {
            Some(grid) => grid.map(|c| c.map(f32::from)),
            None => heights(),
        };
        for (color, target) in self.colors.iter_mut().zip(target) {
            *color = mix(*color, target, BLEND);
        }
        let floor = if cover.is_some() && settings.background {
            DIM
        } else {
            0.0
        };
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

/// Muestra del efecto con música, portada y pulsaciones inventadas, para verlo en pantalla
/// con las luces apagadas. No lee nada del equipo.
pub struct Demo {
    mixer: Mixer,
    start: Instant,
    pressed: u64,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            mixer: Mixer::new(1),
            start: Instant::now(),
            pressed: 0,
        }
    }
}

impl Demo {
    pub fn frame(&mut self, settings: Settings) -> Pixels {
        let now = self.start.elapsed();
        let t = now.as_secs_f32();
        let beat = (-(t * 2.0).fract() * 3.0).exp();
        let levels = std::array::from_fn(|i| {
            let bar = i as f32;
            let wave = 0.5 + 0.5 * (t * (1.7 + 0.45 * bar) + bar * 1.9).sin();
            let bass = (1.0 - bar / 3.0).max(0.0);
            0.12 + 0.62 * wave * (1.0 - bass) + 0.8 * beat * bass
        });
        // Una portada de atardecer: azul arriba, coral en el centro y ámbar abajo.
        let cover: Grid = std::array::from_fn(|i| {
            let (x, y) = (
                (i % COLUMNS) as f32 / (COLUMNS - 1) as f32,
                (i / COLUMNS) as f32 / (ROWS - 1) as f32,
            );
            let (top, middle, bottom) = (
                [30.0, 90.0, 255.0],
                [255.0, 60.0, 70.0],
                [255.0, 150.0, 20.0],
            );
            let y = (y + 0.25 * (x - 0.5)).clamp(0.0, 1.0);
            let color = if y < 0.5 {
                mix(top, middle, y * 2.0)
            } else {
                mix(middle, bottom, y * 2.0 - 1.0)
            };
            color.map(|c| c as u8)
        });
        // Dos pulsaciones por segundo, repartidas por el teclado.
        let press = now.as_millis() as u64 / 500;
        if press != self.pressed {
            self.pressed = press;
            let slot = KEYS[press as usize * 29 % KEYS.len()].slot;
            self.mixer.key(slot, true, now);
            self.mixer.key(slot, false, now);
        }
        self.mixer.frame(settings, &levels, Some(&cover), now)
    }
}

#[cfg(windows)]
pub use sources::{Sources, preview};

#[cfg(windows)]
mod sources {
    use super::Mixer;
    use crate::console;
    use crate::control::{Control, Mode, Settings};
    use crate::cover::{self, Grid};
    use crate::keys::{COLUMNS, KEYS, ROWS};
    use crate::lighting::Pixels;
    use crate::spectrum::{self, Levels};
    use crate::typing::Listener;
    use std::fmt::Write as _;
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::{Duration, Instant, SystemTime};

    /// Cada origen vive en su hilo, así una consulta lenta no detiene los cuadros.
    /// La portada y las teclas solo se leen mientras el ajuste correspondiente lo pide.
    pub struct Sources {
        control: Arc<Control>,
        mixer: Mixer,
        start: Instant,
        /// Último momento en que llegó el sonido.
        heard: Duration,
        levels: Arc<Mutex<Option<Levels>>>,
        cover: Option<Arc<Mutex<Option<Grid>>>>,
        typing: Option<Listener>,
    }

    impl Sources {
        /// La vista previa simula las pulsaciones, así que no puede escuchar las reales.
        pub fn start(control: Arc<Control>, may_listen: bool) -> Self {
            let levels = Arc::new(Mutex::new(None));
            let weak = Arc::downgrade(&levels);
            thread::spawn(move || spectrum::listen(weak));
            let seed = SystemTime::UNIX_EPOCH
                .elapsed()
                .map_or(1, |t| t.subsec_nanos());
            Self {
                mixer: Mixer::new(seed),
                start: Instant::now(),
                heard: Duration::ZERO,
                levels,
                cover: None,
                typing: may_listen.then(|| Listener::start(Arc::clone(&control))),
                control,
            }
        }

        /// Abre o cierra orígenes cuando cambian los ajustes.
        fn adapt(&mut self, settings: Settings) {
            match settings.mode {
                Mode::Cover if self.cover.is_none() => {
                    let cover = Arc::new(Mutex::new(None));
                    let weak = Arc::downgrade(&cover);
                    thread::spawn(move || cover::watch(weak));
                    self.cover = Some(cover);
                }
                Mode::Spectrum => self.cover = None,
                Mode::Cover => (),
            }
            // Al dejar de pedirlas se cancela la suscripción y no se recibe ninguna tecla.
            if let Some(typing) = &self.typing {
                typing.want(settings.keys);
            }
        }

        pub fn frame(&mut self) -> (Pixels, String) {
            let settings = self.control.settings();
            self.adapt(settings);
            let now = self.start.elapsed();
            for event in self.typing.iter().flat_map(Listener::events) {
                match event {
                    Ok(event) => self.mixer.key(event.slot, event.down, now),
                    Err(e) => {
                        console::line(format_args!("\nSin luz al pulsar teclas. {e}"));
                        self.control.update(|s| {
                            s.message = Some(format!("Las teclas no se iluminarán. {e}"));
                        });
                    }
                }
            }
            let levels = self.levels.lock().ok().and_then(|x| *x);
            let cover = self
                .cover
                .as_ref()
                .and_then(|x| x.lock().ok().and_then(|x| *x));
            if levels.is_some() {
                self.heard = now;
            }
            self.control.sound(levels.is_some(), now - self.heard);
            self.control.update(|s| s.cover = cover.is_some());
            let status = format!(
                "audio {}  portada {}",
                if levels.is_some() {
                    "sí        "
                } else {
                    "conectando"
                },
                if cover.is_some() { "sí" } else { "no" },
            );
            let levels = levels.unwrap_or_default();
            let pixels = self.mixer.frame(settings, &levels, cover.as_ref(), now);
            (pixels, status)
        }
    }

    /// Dibuja el teclado en la consola. Las pulsaciones son simuladas.
    pub fn preview(mode: Mode) {
        println!("SIMULACIÓN · sin abrir el teclado ni leer tus teclas · pulsaciones ficticias");
        let settings = Settings {
            mode,
            ..Settings::default()
        };
        let mut sources = Sources::start(Arc::new(Control::new(settings)), false);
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
    const COVER: Settings = Settings {
        mode: Mode::Cover,
        keys: true,
        background: true,
    };
    const SPECTRUM: Settings = Settings {
        mode: Mode::Spectrum,
        ..COVER
    };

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
        let mut mixer = Mixer::new(1);
        assert_eq!(mixer.frame(SPECTRUM, &SILENCE, None, ms(0)), [[0; 3]; 96]);

        let mut levels = SILENCE;
        levels[0] = 1.0;
        levels[1] = 4.0 / ROWS as f32;
        let pixels = mixer.frame(SPECTRUM, &levels, None, ms(100));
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
        let mut mixer = Mixer::new(1);
        let cover = [[200, 100, 0]; COLUMNS * ROWS];
        for _ in 0..60 {
            mixer.frame(COVER, &SILENCE, Some(&cover), ms(0));
        }
        let quiet = mixer.frame(COVER, &SILENCE, Some(&cover), ms(0))[slot_at(2, 4)];
        assert_eq!(quiet, [10, 5, 0]);
        let loud = mixer.frame(COVER, &[1.0; BARS], Some(&cover), ms(0))[slot_at(2, 4)];
        assert_eq!(loud, [200, 100, 0]);
    }

    #[test]
    fn background_and_keys_can_be_turned_off() {
        let mut mixer = Mixer::new(1);
        let cover = [[200, 100, 0]; COLUMNS * ROWS];
        let dark = Settings {
            background: false,
            ..COVER
        };
        assert_eq!(
            mixer.frame(dark, &SILENCE, Some(&cover), ms(0)),
            [[0; 3]; 96]
        );
        let full = mixer.frame(dark, &[1.0; BARS], Some(&cover), ms(0));
        assert_ne!(full[slot_at(0, 0)], [0; 3]);

        mixer.key(9, true, ms(0));
        assert_ne!(mixer.frame(dark, &SILENCE, None, ms(10))[9], [0; 3]);
        let quiet = Settings {
            keys: false,
            ..dark
        };
        assert_eq!(mixer.frame(quiet, &SILENCE, None, ms(20))[9], [0; 3]);
        // Al volver a activarlas no reaparece una pulsación antigua.
        assert_eq!(mixer.frame(dark, &SILENCE, None, ms(30))[9], [0; 3]);
    }

    #[test]
    fn the_demo_lights_the_keyboard_and_follows_the_settings() {
        let mut demo = Demo::default();
        let lit = |pixels: Pixels| pixels.iter().filter(|p| **p != [0; 3]).count();
        // Con fondo se ve toda la portada. Sin él, solo las barras.
        for _ in 0..30 {
            demo.frame(COVER);
        }
        assert!(lit(demo.frame(COVER)) > 75);
        let dark = lit(demo.frame(Settings {
            background: false,
            ..COVER
        }));
        assert!((8..70).contains(&dark), "{dark}");
    }

    #[test]
    fn a_press_shines_then_fades_in_two_seconds() {
        let mut mixer = Mixer::new(7);
        mixer.key(9, true, ms(0));
        mixer.key(9, false, ms(50));
        let light = |mixer: &mut Mixer, t| {
            let [r, g, b] = mixer.frame(SPECTRUM, &SILENCE, None, ms(t))[9];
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
        let mut mixer = Mixer::new(7);
        mixer.key(9, true, ms(0));
        let first = mixer.frame(SPECTRUM, &SILENCE, None, ms(0))[9];
        for t in (500..5000).step_by(33) {
            mixer.key(9, true, ms(t));
            assert_eq!(mixer.frame(SPECTRUM, &SILENCE, None, ms(t))[9], first);
        }
        let mut last = first;
        for t in (5000..6000).step_by(100) {
            mixer.key(9, false, ms(t));
            mixer.key(9, true, ms(t));
            let next = mixer.frame(SPECTRUM, &SILENCE, None, ms(t))[9];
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
