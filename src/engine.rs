//! Enciende y apaga las luces en segundo plano. Ninguna función bloquea la interfaz,
//! salvo `finish`.
use crate::control::{Control, Mode, Phase, Settings, Status};
use crate::lighting::Pixels;
use crate::show::Demo;
use serde_json::{Value, json};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use std::{env, fs};

type Session = fn(&Arc<Control>) -> Result<(), String>;

/// Un color por índice de luz. Las posiciones están en `keys::CAPS`.
pub struct Preview {
    pub lights: Pixels,
    /// Es lo que muestra el teclado, no una muestra.
    pub live: bool,
}

pub struct Engine {
    control: Arc<Control>,
    demo: Demo,
    session: Session,
    worker: Option<JoinHandle<()>>,
    file: Option<PathBuf>,
}

impl Engine {
    /// Recupera los ajustes guardados. No abre el teclado ni lee nada hasta `turn_on`.
    pub fn new() -> Self {
        let file = env::var_os("APPDATA").map(|dir| {
            PathBuf::from(dir)
                .join("chofikeyboard")
                .join("ajustes.json")
        });
        let settings = file.as_deref().map(load).unwrap_or_default();
        Self {
            control: Arc::new(Control::new(settings)),
            demo: Demo::default(),
            session,
            worker: None,
            file,
        }
    }

    /// Para probar la interfaz sin teclado. No lo abre, no lee las teclas ni guarda ajustes.
    pub fn simulated() -> Self {
        Self {
            control: Arc::default(),
            demo: Demo::default(),
            session: rehearsal,
            worker: None,
            file: None,
        }
    }

    pub fn settings(&self) -> Settings {
        self.control.settings()
    }

    /// Se aplica al momento, también con las luces encendidas, y se guarda.
    pub fn set_settings(&self, settings: Settings) {
        self.control.set_settings(settings);
        if let Some(file) = &self.file
            && let Err(e) = save(file, settings)
        {
            self.control
                .tell(format!("No se pudieron guardar los ajustes. {e}"));
        }
    }

    pub fn status(&self) -> Status {
        self.control.status()
    }

    /// Los colores del teclado para dibujarlo. Con las luces encendidas son los del último
    /// cuadro enviado. Si no, una muestra del efecto elegido con música inventada.
    pub fn preview(&mut self) -> Preview {
        match self.control.lights() {
            Some(lights) => Preview { lights, live: true },
            None => Preview {
                lights: self.demo.frame(self.settings()),
                live: false,
            },
        }
    }

    pub fn turn_on(&mut self) {
        if self.status().phase != Phase::Off {
            return;
        }
        // Estado nuevo en cada sesión, por si un hilo de la anterior quedó atascado.
        let control = Arc::new(Control::new(self.settings()));
        control.begin();
        self.control = Arc::clone(&control);
        let session = self.session;
        self.worker = Some(thread::spawn(move || {
            // Un fallo interno no debe dejar la interfaz esperando para siempre.
            let result = catch_unwind(AssertUnwindSafe(|| session(&control)));
            control.set_lights(None);
            control.end(match result {
                Ok(result) => result.err(),
                Err(_) => Some("Las luces se detuvieron por un error interno.".into()),
            });
        }));
    }

    /// Pide el final. El teclado tarda unos 9 segundos en quedar libre.
    pub fn turn_off(&self) {
        self.control.request_stop();
    }

    /// Apaga y espera a que termine. Para usar al cerrar, ya sin ventana.
    pub fn finish(&mut self) {
        self.turn_off();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(windows)]
fn session(control: &Arc<Control>) -> Result<(), String> {
    use crate::device::{self, Route};
    use crate::{live, transport, windows};
    let devices = windows::devices().map_err(|e| e.to_string())?;
    let keyboard = device::select(&devices, Route::Usb).map_err(|_| {
        "No encuentro el K673 por cable. Conéctalo por USB y pon el interruptor en modo USB."
            .to_string()
    })?;
    let plan = live::Plan::app(Arc::clone(control));
    match transport::live(keyboard.clone(), plan) {
        // Sin resultado, se apagó antes del primer color.
        Ok(None) => Ok(()),
        Ok(Some(outcome)) if outcome.clean() => Ok(()),
        Ok(Some(outcome)) => Err(outcome.problem()),
        Err(e) => Err(e),
    }
}

#[cfg(not(windows))]
fn session(_: &Arc<Control>) -> Result<(), String> {
    Err("Por ahora solo funciona en Windows. La versión de macOS todavía no está lista.".into())
}

/// Mismas fases y tiempos parecidos a los reales, con el sonido y la portada de verdad.
fn rehearsal(control: &Arc<Control>) -> Result<(), String> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(3) {
        if control.stop_requested() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(50));
    }
    if !control.start() {
        return Ok(());
    }
    #[cfg(windows)]
    let mut sources = crate::show::Sources::start(Arc::clone(control), false);
    let mut frame = || {
        #[cfg(windows)]
        control.set_lights(Some(sources.frame().0));
        thread::sleep(Duration::from_millis(100));
    };
    while !control.stop_requested() {
        frame();
    }
    (0..20).for_each(|_| frame());
    control.set_lights(None);
    thread::sleep(Duration::from_secs(7));
    Ok(())
}

/// Un archivo ausente, dañado o incompleto deja los valores normales.
fn load(file: &Path) -> Settings {
    let normal = Settings::default();
    let saved: Value = fs::read_to_string(file)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    Settings {
        mode: saved["modo"]
            .as_str()
            .and_then(|m| Mode::parse(m).ok())
            .unwrap_or(normal.mode),
        keys: saved["teclas"].as_bool().unwrap_or(normal.keys),
        background: saved["fondo"].as_bool().unwrap_or(normal.background),
    }
}

fn save(file: &Path, settings: Settings) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let data = json!({
        "modo": settings.mode.name(),
        "teclas": settings.keys,
        "fondo": settings.background,
    });
    fs::write(file, format!("{data:#}\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_a_restart_and_bad_files() {
        let dir = env::temp_dir().join(format!("chofikeyboard-ajustes-{}", std::process::id()));
        let file = dir.join("sub").join("ajustes.json");
        assert_eq!(load(&file), Settings::default());

        let chosen = Settings {
            mode: Mode::Spectrum,
            keys: false,
            background: false,
        };
        save(&file, chosen).unwrap();
        assert_eq!(load(&file), chosen);

        fs::write(&file, r#"{"modo": "otro", "teclas": false}"#).unwrap();
        let partial = load(&file);
        assert_eq!(partial.mode, Settings::default().mode);
        assert!(!partial.keys && partial.background);

        fs::write(&file, "roto").unwrap();
        assert_eq!(load(&file), Settings::default());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn turning_off_when_already_off_changes_nothing() {
        let mut engine = Engine::simulated();
        engine.turn_off();
        assert_eq!(engine.status(), Status::default());
        engine.finish();
        assert_eq!(engine.status().phase, Phase::Off);
    }

    #[test]
    fn a_failed_session_always_reports_why() {
        let run = |session: Session| {
            let mut engine = Engine {
                session,
                ..Engine::simulated()
            };
            engine.turn_on();
            engine.finish();
            engine.status()
        };
        // También cuando ya se había pedido apagar.
        let failed = run(|control| {
            control.request_stop();
            Err("plazo agotado".into())
        });
        assert_eq!(failed.phase, Phase::Off);
        assert_eq!(failed.message.as_deref(), Some("plazo agotado"));
        assert_eq!(run(|_| Ok(())), Status::default());
    }
}
