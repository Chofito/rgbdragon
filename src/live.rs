//! Color temporal y acotado por USB para la variante BA.
//! Cabecera y orden RGB contrastados con Steammaker212 y Nicx-ARG, véase INVESTIGATION.md.
//! Este módulo no contiene ninguna operación que escriba el perfil.
use crate::audio;
use crate::console;
use crate::control::{Control, Phase};
use crate::device::Route;
use crate::lighting::{self, Pixels};
use crate::profile::{self, Profile};
use crate::protocol::{self, Answer, Request};
#[cfg(windows)]
use crate::show;
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

/// Observado el 23 de diciembre de 2026 en la primera prueba real.
pub const WARNING: &str = "AVISO. No escribas ni gires la rueda hasta que termine el comando. En esta unidad una tecla se quedó repitiendo al volver el efecto normal.";

const NOTICE: &str = "Pulsa Enter para terminar. Después no toques el teclado ni la rueda hasta que aparezca el resultado, unos 9 s.";

const TYPING: &str = "Este modo lee qué tecla del K673 pulsas para encenderla. No la guarda ni la envía a ningún sitio.";

/// Duraciones máximas. Los modos de audio terminan antes con Enter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    frames: u32,
    window: Duration,
}

const COLOR: Limits = Limits {
    frames: 30,
    window: Duration::from_secs(3),
};
const AUDIO: Limits = Limits {
    frames: 18_000,
    window: Duration::from_secs(30 * 60),
};
/// Sin límite de tiempo. Termina al pedirlo o si el envío se detiene.
const SHOW: Limits = Limits {
    frames: u32::MAX,
    window: Duration::MAX,
};

const PERIOD: Duration = Duration::from_millis(100);
// Una variante cercana dejó de mostrar color por encima de unos 15 cuadros/s.
const MIN_GAP: Duration = Duration::from_millis(70);
const SETTLE: Duration = Duration::from_secs(1);
// Tras una pausa larga, por ejemplo una suspensión, el efecto normal pudo volver.
// Reanudar el color añadiría otro cambio de efecto sin aviso.
const STALL: Duration = Duration::from_secs(1);
// Al terminar se sigue enviando color hasta que la tecla esté suelta. El cambio
// de efecto fue el momento en que se repitió una tecla.
const RELEASE: Duration = Duration::from_secs(2);
// Sin consultas mientras vuelve el efecto normal, para no coincidir con el cambio.
const QUIET: Duration = Duration::from_secs(5);

const HEADER: [u8; 8] = [6, 8, 0, 0, 1, 0, 0x7a, 1];
const SLOTS_END: usize = HEADER.len() + 96 * 3;

/// Único informe de color que puede salir de la CLI. Sin campos editables.
pub struct Frame([u8; 520]);

impl Frame {
    fn uniform(rgb: [u8; 3]) -> Self {
        Self::new([rgb; 96])
    }

    fn new(colors: Pixels) -> Self {
        let mut bytes = [0; 520];
        bytes[..8].copy_from_slice(&HEADER);
        let slots = bytes[8..].as_chunks_mut::<3>().0;
        slots[..126].copy_from_slice(&lighting::live_pixels(colors));
        Self(bytes)
    }

    /// Comprueba de nuevo la cabecera y el relleno justo antes de cada envío.
    pub fn checked(&self) -> Result<&[u8; 520], &'static str> {
        if self.0[..8] != HEADER || self.0[SLOTS_END..].iter().any(|&b| b != 0) {
            return Err("Cuadro Live inválido. Sin envío.");
        }
        Ok(&self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    Fixed([u8; 3]),
    Audio(audio::Mode),
    /// Lo que elija la persona en los ajustes, que pueden cambiar sobre la marcha.
    Show,
}

/// Origen del color y condiciones de la sesión.
pub struct Plan {
    source: Source,
    limits: Limits,
    /// Respaldo USB que debe coincidir. Sin él se compara solo el antes y el después.
    expected: Option<Profile>,
    control: Arc<Control>,
}

pub type Paint = Box<dyn FnMut() -> Result<Pixels, String>>;

impl Plan {
    pub fn color(color: &str, expected: Profile) -> Result<Self, String> {
        Self::new(Source::Fixed(lighting::parse_rgb(color)?), COLOR, expected)
    }

    pub fn audio(mode: audio::Mode, expected: Profile) -> Result<Self, String> {
        Self::new(Source::Audio(mode), AUDIO, expected)
    }

    pub fn show(control: Arc<Control>, expected: Profile) -> Result<Self, String> {
        let mut plan = Self::new(Source::Show, SHOW, expected)?;
        plan.control = control;
        Ok(plan)
    }

    /// Para la interfaz gráfica, que no pide un respaldo.
    pub fn app(control: Arc<Control>) -> Self {
        Self {
            source: Source::Show,
            limits: SHOW,
            expected: None,
            control,
        }
    }

    fn new(source: Source, limits: Limits, expected: Profile) -> Result<Self, String> {
        if expected.integrity != "usb-5aa5" {
            return Err("La prueba requiere un respaldo tomado por USB.".into());
        }
        Ok(Self {
            source,
            limits,
            expected: Some(expected),
            control: Arc::default(),
        })
    }

    pub fn control(&self) -> &Arc<Control> {
        &self.control
    }

    pub fn waits_for_enter(&self) -> bool {
        !matches!(self.source, Source::Fixed(_))
    }

    pub fn notice(&self) -> String {
        match self.source {
            Source::Fixed(_) => WARNING.into(),
            Source::Audio(_) => NOTICE.into(),
            Source::Show if self.control.settings().keys => format!("{TYPING}\n{NOTICE}"),
            Source::Show => NOTICE.into(),
        }
    }

    /// Se llama en el hilo que transmite, porque el medidor de audio no puede cambiar de hilo.
    pub fn paint(&self) -> Result<Paint, String> {
        match self.source {
            Source::Fixed(rgb) => Ok(Box::new(move || Ok([rgb; 96]))),
            #[cfg(windows)]
            Source::Audio(mode) => {
                let mut meter = audio::Meter::open()?;
                let mut follower = audio::Follower::new(mode);
                let mut last = follower.color(meter.read()?);
                Ok(Box::new(move || {
                    // Al desconectar unos audífonos cambia la salida. Se abre la nueva y,
                    // si no hay ninguna, se mantiene el color para no cortar sin aviso.
                    let reading = meter.read().or_else(|_| {
                        meter = audio::Meter::open()?;
                        meter.read()
                    });
                    let status = match reading {
                        Ok(reading) => {
                            last = follower.color(reading);
                            reading.to_string()
                        }
                        Err(_) => "sin salida de audio      ".into(),
                    };
                    let [r, g, b] = last;
                    console::write(format_args!(
                        "\r  {status}  #{r:02X}{g:02X}{b:02X}  Enter para terminar "
                    ));
                    Ok([last; 96])
                }))
            }
            #[cfg(windows)]
            Source::Show => {
                let mut sources = show::Sources::start(Arc::clone(&self.control), true);
                Ok(Box::new(move || {
                    let (pixels, status) = sources.frame();
                    console::write(format_args!("\r  {status}  Enter para terminar "));
                    Ok(pixels)
                }))
            }
            #[cfg(not(windows))]
            Source::Audio(_) | Source::Show => Err("El audio requiere Windows.".into()),
        }
    }
}

pub trait Link {
    fn ask(&mut self, req: Request) -> Result<Vec<u8>, String>;
    /// Envía el cuadro una vez, sin reintentos.
    fn show(&mut self, frame: &Frame) -> Result<(), String>;
    fn pause(&mut self, duration: Duration) -> Result<(), String>;
    fn clock(&self) -> Duration;
}

#[derive(Debug, PartialEq, Eq)]
pub struct Outcome {
    pub frames: u32,
    pub elapsed: Duration,
    pub stopped: Option<String>,
    /// Bytes del perfil que cambiaron durante la prueba, o por qué no se pudo releer.
    pub changes: Result<Vec<(usize, u8, u8)>, String>,
}

impl Outcome {
    pub fn clean(&self) -> bool {
        self.stopped.is_none() && self.changes == Ok(vec![])
    }
}

impl Outcome {
    /// Explicación breve para la interfaz. El detalle completo es el de la consola.
    pub fn problem(&self) -> String {
        let profile = match &self.changes {
            Ok(changes) if changes.is_empty() => None,
            Ok(changes) => Some(format!(
                "La configuración del teclado cambió en {} bytes durante la sesión. Revísala antes de seguir.",
                changes.len()
            )),
            Err(e) => Some(format!("No se pudo comprobar el teclado al terminar. {e}")),
        };
        let stopped = self
            .stopped
            .as_ref()
            .map(|reason| format!("Las luces se detuvieron. {reason}"));
        let problems: Vec<_> = [profile, stopped].into_iter().flatten().collect();
        problems.join(" ")
    }
}

impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "Windows aceptó {} cuadros en {} ms. Eso no demuestra que el color se viera.",
            self.frames,
            self.elapsed.as_millis()
        )?;
        if let Some(reason) = &self.stopped {
            writeln!(f, "Envío interrumpido, sin reintentos. {reason}")?;
        }
        match &self.changes {
            Ok(changes) if changes.is_empty() => {
                f.write_str("Perfil releído. Los 128 bytes siguen iguales.")
            }
            Ok(changes) => write!(
                f,
                "ATENCIÓN. El perfil cambió y no se ha restaurado: {changes:02X?}"
            ),
            Err(e) => write!(f, "No se pudo releer el perfil. {e}"),
        }
    }
}

/// La identidad previa cambia la respuesta pendiente del teclado. Así una
/// lectura de perfil atrasada no puede pasar por una nueva.
fn read(link: &mut impl Link) -> Result<Profile, String> {
    let identity = protocol::run(Route::Usb, true, |req| link.ask(req))?;
    if !matches!(
        identity,
        Answer::Identity {
            signature: profile::BA,
            ..
        }
    ) {
        return Err("Solo se admite la variante BA.".into());
    }
    profile::decode(Route::Usb, &link.ask(Request::UsbProfile)?)
}

/// Descuenta lo que tardó el envío, sin acelerar para recuperar retrasos.
fn gap(spent: Duration) -> Duration {
    PERIOD.saturating_sub(spent).max(MIN_GAP)
}

fn stream(
    link: &mut impl Link,
    limits: Limits,
    control: &Control,
    paint: &mut impl FnMut() -> Result<Pixels, String>,
) -> (u32, Option<String>) {
    let start = link.clock();
    let mut frames = 0;
    let mut stopping: Option<Duration> = None;
    let mut last = start;
    // Una vez pedido el final manda RELEASE, aunque el tope llegue antes.
    while stopping.is_some()
        || frames < limits.frames && link.clock().saturating_sub(start) < limits.window
    {
        match stopping {
            Some(at) if link.clock().saturating_sub(at) >= RELEASE => break,
            None if control.stop_requested() => {
                stopping = Some(link.clock());
                control.set_phase(Phase::Stopping);
                console::line(format_args!("\nTerminando. Suelta el teclado y la rueda."));
            }
            _ => (),
        }
        let before = link.clock();
        let colors = match paint() {
            Ok(colors) => colors,
            Err(e) => return (frames, Some(e)),
        };
        let now = link.clock();
        if now.saturating_sub(last) > STALL {
            return (frames, Some("El envío estuvo detenido más de 1 s.".into()));
        }
        last = now;
        if let Err(e) = link.show(&Frame::new(colors)) {
            return (frames, Some(e));
        }
        control.set_lights(Some(colors));
        frames += 1;
        let spent = link.clock().saturating_sub(before);
        if let Err(e) = link.pause(gap(spent)) {
            return (frames, Some(e));
        }
    }
    (frames, None)
}

/// Identidad BA, perfil igual al respaldo, cuadros y relectura. Todo en la misma sesión.
/// `None` si se pidió parar antes del primer cuadro. Cualquier otro final sin color es un error.
/// Se queda con `paint` para soltarlo con el último cuadro.
pub fn run(
    link: &mut impl Link,
    plan: &Plan,
    mut paint: impl FnMut() -> Result<Pixels, String>,
) -> Result<Option<Outcome>, String> {
    let before = read(link).map_err(|e| format!("{e} Sin enviar color."))?;
    if let Some(expected) = &plan.expected {
        let differences = expected.differences(&before);
        if !differences.is_empty() {
            return Err(format!(
                "El perfil actual difiere del respaldo: {differences:02X?}. Sin enviar color."
            ));
        }
    }
    link.pause(SETTLE)?;
    if !plan.control.start() {
        return Ok(None);
    }
    let start = link.clock();
    let (frames, stopped) = stream(link, plan.limits, &plan.control, &mut paint);
    // Sin color ya no hacen falta el sonido, la portada ni las teclas.
    drop(paint);
    plan.control.set_phase(Phase::Stopping);
    plan.control.set_lights(None);
    let elapsed = link.clock().saturating_sub(start);
    console::line(format_args!(
        "\nFin del color. {} s sin consultas.",
        QUIET.as_secs()
    ));
    // Dejar que vuelva su efecto y releer, también tras un envío fallido.
    let changes = link
        .pause(QUIET)
        .and_then(|()| read(link))
        .map(|after| before.differences(&after));
    Ok(Some(Outcome {
        frames,
        elapsed,
        stopped,
        changes,
    }))
}

/// Construye el cuadro en RAM, sin abrir dispositivos.
pub fn preview(color: &str) -> Result<(), String> {
    let rgb = lighting::parse_rgb(color)?;
    let frame = Frame::uniform(rgb);
    let bytes = frame.checked()?;
    let lit = bytes[8..SLOTS_END]
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|p| **p != [0; 3])
        .count();
    println!("SIMULACIÓN LIVE USB · sin abrir dispositivos");
    println!(
        "Con --confirm: identidad BA, perfil igual al respaldo, hasta {} cuadros en {} s y relectura.",
        COLOR.frames,
        COLOR.window.as_secs()
    );
    println!(
        "Cuadro de 520 bytes {:02X?}… · {lit} posiciones iluminadas de 82",
        &bytes[..14]
    );
    println!("0 informes enviados. No se escribiría el perfil.");
    println!("{WARNING}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Weak;

    const RGB: [u8; 3] = [0xff, 0, 0x55];

    fn profile_with(byte: u8) -> Profile {
        let mut bytes = [byte; 128];
        bytes[126..].copy_from_slice(&[0x5a, 0xa5]);
        Profile {
            bytes,
            integrity: "usb-5aa5",
        }
    }

    fn plan() -> Plan {
        Plan::color("#FF0055", profile_with(4)).unwrap()
    }

    fn run_color(link: &mut Fake) -> Result<Outcome, String> {
        let plan = plan();
        run(link, &plan, &mut plan.paint()?).map(Option::unwrap)
    }

    struct Fake {
        now: Duration,
        cost: Duration,
        model: u8,
        profiles: Vec<Profile>,
        fail_at: Option<u32>,
        stop_at: Option<(Duration, Arc<Control>)>,
        /// Lo que retiene el origen del color mientras existe.
        source: Weak<()>,
        log: Vec<&'static str>,
        sent_at: Vec<Duration>,
    }

    impl Fake {
        fn new(profiles: &[u8]) -> Self {
            Self {
                now: Duration::ZERO,
                cost: Duration::from_millis(5),
                model: 0xba,
                profiles: profiles.iter().rev().map(|&b| profile_with(b)).collect(),
                fail_at: None,
                stop_at: None,
                source: Weak::new(),
                log: vec![],
                sent_at: vec![],
            }
        }
    }

    impl Link for Fake {
        fn ask(&mut self, req: Request) -> Result<Vec<u8>, String> {
            let mut reply = req.frame().to_vec();
            match req {
                Request::UsbIdentity => {
                    self.log.push("id");
                    reply[8..14].copy_from_slice(&[3, 0, 0, 0, 0, self.model]);
                }
                Request::UsbProfile => {
                    self.log.push("perfil");
                    let p = self.profiles.pop().ok_or("timeout")?;
                    reply[8..136].copy_from_slice(&p.bytes);
                }
                _ => panic!("consulta ajena a USB"),
            }
            Ok(reply)
        }

        fn show(&mut self, frame: &Frame) -> Result<(), String> {
            frame.checked()?;
            if self.fail_at == Some(self.sent_at.len() as u32) {
                self.log.push("fallo");
                return Err("desconectado".into());
            }
            if self.sent_at.is_empty() {
                self.log.push("color");
            }
            self.sent_at.push(self.now);
            self.now += self.cost;
            Ok(())
        }

        fn pause(&mut self, duration: Duration) -> Result<(), String> {
            self.now += duration;
            if duration == QUIET {
                assert!(self.source.upgrade().is_none(), "sigue leyendo sin color");
            }
            if let Some((at, control)) = &self.stop_at
                && self.now >= *at
            {
                control.request_stop();
            }
            Ok(())
        }

        fn clock(&self) -> Duration {
            self.now
        }
    }

    #[test]
    fn frame_matches_both_references_byte_by_byte() {
        let frame = Frame::uniform(RGB);
        let bytes = frame.checked().unwrap();
        assert_eq!(bytes[..8], [0x06, 0x08, 0x00, 0x00, 0x01, 0x00, 0x7a, 0x01]);
        // Longitud 378 en little endian y primer píxel, Esc, justo después.
        assert_eq!(u16::from_le_bytes([bytes[6], bytes[7]]), 378);
        assert_eq!(bytes[8..11], RGB);
        assert_eq!(bytes[8 + 90 * 3..][..3], RGB);
        assert_eq!(bytes[8 + 6 * 3..][..3], [0; 3]);
        let lit = bytes[8..]
            .as_chunks::<3>()
            .0
            .iter()
            .filter(|p| **p == RGB)
            .count();
        assert_eq!(lit, 82);
        assert!(bytes[296..].iter().all(|&b| b == 0));
    }

    #[test]
    fn each_light_gets_its_own_color_and_gaps_stay_dark() {
        let colors: Pixels = std::array::from_fn(|i| [i as u8 + 1, 100, 200]);
        let frame = Frame::new(colors);
        let bytes = frame.checked().unwrap();
        for key in &crate::keys::KEYS {
            assert_eq!(bytes[8 + key.slot * 3..][..3], colors[key.slot]);
        }
        let lit = bytes[8..].as_chunks::<3>().0;
        assert_eq!(lit.iter().filter(|p| **p != [0; 3]).count(), 82);
        assert_eq!(bytes[..8], HEADER);
    }

    #[test]
    fn altered_frame_is_never_released() {
        for index in [0, 1, 2, 4, 6, 7, 296, 385, 386, 519] {
            let mut frame = Frame::uniform(RGB);
            frame.0[index] ^= 0x40;
            assert!(frame.checked().is_err(), "{index}");
        }
    }

    #[test]
    fn radio_backup_or_bad_color_never_make_a_plan() {
        let mut radio = profile_with(4);
        radio.integrity = "rx-0..18";
        assert!(Plan::color("#FF0055", radio).is_err());
        assert!(Plan::color("rojo", profile_with(4)).is_err());
    }

    #[test]
    fn full_run_is_bounded_and_rereads_the_profile() {
        let mut link = Fake::new(&[4, 4]);
        let outcome = run_color(&mut link).unwrap();
        assert!(outcome.clean());
        assert_eq!(outcome.frames, 30);
        assert_eq!(link.log, ["id", "perfil", "color", "id", "perfil"]);
        assert!(link.sent_at.windows(2).all(|w| w[1] - w[0] == PERIOD));
        // El reloj simulado no cuenta las consultas. Dos pausas y 30 periodos.
        assert_eq!(link.now, SETTLE + PERIOD * 30 + QUIET);
    }

    #[test]
    fn audio_run_is_bounded_and_stops_if_the_source_fails() {
        let audio_plan = || Plan::audio(audio::Mode::Volume, profile_with(4)).unwrap();
        let plan = audio_plan();
        let mut link = Fake::new(&[4, 4]);
        let mut step = 0.0;
        let mut rising: Paint = Box::new(move || {
            step += 0.01;
            Ok([audio::gradient(step); 96])
        });
        let outcome = run(&mut link, &plan, &mut rising).unwrap().unwrap();
        assert!(outcome.clean());
        // Sin Enter termina por tiempo a los 30 minutos.
        assert_eq!(outcome.frames, 18_000);
        assert_eq!(outcome.elapsed, Duration::from_secs(1800));
        assert!(link.sent_at.windows(2).all(|w| w[1] - w[0] == PERIOD));

        // Con Enter siguen los cuadros 2 s, y después silencio antes de releer.
        let mut link = Fake::new(&[4, 4]);
        link.stop_at = Some((SETTLE + Duration::from_secs(4), Arc::clone(plan.control())));
        let outcome = run(&mut link, &plan, &mut rising).unwrap().unwrap();
        assert!(outcome.clean());
        assert_eq!(outcome.elapsed, Duration::from_secs(4) + RELEASE);
        assert_eq!(outcome.frames, 60);
        assert_eq!(link.now, SETTLE + outcome.elapsed + QUIET);

        // Con Enter justo antes del tope también se completan los 2 s.
        let late = audio_plan();
        let mut link = Fake::new(&[4, 4]);
        let at = AUDIO.window - PERIOD * 5;
        link.stop_at = Some((SETTLE + at, Arc::clone(late.control())));
        let outcome = run(&mut link, &late, &mut rising).unwrap().unwrap();
        assert!(outcome.clean());
        assert_eq!(outcome.elapsed, at + RELEASE);

        // El espectáculo no tiene tope de tiempo, pero sí responde a Enter.
        let endless = Plan::show(Arc::default(), profile_with(4)).unwrap();
        let mut link = Fake::new(&[4, 4]);
        link.stop_at = Some((
            SETTLE + Duration::from_secs(7200),
            Arc::clone(endless.control()),
        ));
        let outcome = run(&mut link, &endless, &mut rising).unwrap().unwrap();
        assert!(outcome.clean());
        assert_eq!(outcome.elapsed, Duration::from_secs(7200) + RELEASE);

        // Enter anticipado o consola sin entrada.
        let mut link = Fake::new(&[4, 4]);
        assert!(plan.control().stop_requested());
        assert_eq!(run(&mut link, &plan, &mut rising), Ok(None));
        assert_eq!(link.log, ["id", "perfil"]);

        let mut link = Fake::new(&[4, 4]);
        let mut left = 5;
        let mut broken: Paint = Box::new(move || {
            left -= 1;
            if left < 0 {
                Err("sin salida".into())
            } else {
                Ok([RGB; 96])
            }
        });
        let outcome = run(&mut link, &audio_plan(), &mut broken).unwrap().unwrap();
        assert_eq!(outcome.frames, 5);
        assert!(!outcome.clean());
        assert_eq!(outcome.changes, Ok(vec![]));
    }

    #[test]
    fn the_app_needs_no_backup_but_still_compares_before_and_after() {
        let control: Arc<Control> = Arc::default();
        let plan = Plan::app(Arc::clone(&control));
        let mut fixed: Paint = Box::new(|| Ok([RGB; 96]));

        // Cualquier perfil BA válido sirve de punto de partida.
        let mut link = Fake::new(&[9, 9]);
        link.stop_at = Some((SETTLE + PERIOD * 5, Arc::clone(&control)));
        assert!(control.begin());
        let outcome = run(&mut link, &plan, &mut fixed).unwrap().unwrap();
        assert!(outcome.clean());
        assert_eq!(control.status().phase, Phase::Stopping);

        let mut link = Fake::new(&[9, 8]);
        link.stop_at = Some((SETTLE + PERIOD * 5, Arc::clone(&control)));
        control.end(None);
        assert!(control.begin());
        let outcome = run(&mut link, &plan, &mut fixed).unwrap().unwrap();
        assert!(!outcome.clean());
        assert!(outcome.problem().contains("cambió"));

        let mut other = Fake::new(&[9, 9]);
        other.model = 0x73;
        control.end(None);
        assert!(control.begin());
        assert!(run(&mut other, &plan, &mut fixed).is_err());
        assert_eq!(other.log, ["id"]);
    }

    #[test]
    fn sound_cover_and_keys_are_released_with_the_last_frame() {
        for fail_at in [None, Some(2)] {
            let mut link = Fake::new(&[4, 4]);
            link.fail_at = fail_at;
            let token = Arc::new(());
            link.source = Arc::downgrade(&token);
            // `Fake::pause` lo comprueba al empezar el silencio final.
            let outcome = run(&mut link, &plan(), move || {
                let _held = &token;
                Ok([RGB; 96])
            });
            assert!(outcome.unwrap().unwrap().frames > 0);
        }
    }

    #[test]
    fn slow_device_ends_by_time_without_bursts() {
        let mut link = Fake::new(&[4, 4]);
        link.cost = Duration::from_millis(400);
        let outcome = run_color(&mut link).unwrap();
        assert_eq!(outcome.frames, 7);
        assert!(
            link.sent_at
                .windows(2)
                .all(|w| w[1] - w[0] == link.cost + MIN_GAP)
        );
        // Tras una interrupción larga no se reanuda el color.
        let mut link = Fake::new(&[4, 4]);
        link.cost = STALL;
        let outcome = run_color(&mut link).unwrap();
        assert_eq!(outcome.frames, 1);
        assert!(!outcome.clean());
        assert_eq!(outcome.changes, Ok(vec![]));

        assert_eq!(gap(Duration::ZERO), PERIOD);
        assert_eq!(gap(Duration::from_secs(9)), MIN_GAP);
    }

    #[test]
    fn no_color_for_other_variant_or_changed_profile() {
        let mut other = Fake::new(&[4, 4]);
        other.model = 0x73;
        assert!(run_color(&mut other).is_err());
        assert_eq!(other.log, ["id"]);

        let mut changed = Fake::new(&[5, 5]);
        assert!(run_color(&mut changed).is_err());
        assert_eq!(changed.log, ["id", "perfil"]);

        let mut silent = Fake::new(&[]);
        assert!(run_color(&mut silent).is_err());
        assert_eq!(silent.log, ["id", "perfil"]);
    }

    #[test]
    fn failed_frame_stops_and_still_reads_the_profile() {
        for failed in [0, 3] {
            let mut link = Fake::new(&[4, 4]);
            link.fail_at = Some(failed);
            let outcome = run_color(&mut link).unwrap();
            assert_eq!(outcome.frames, failed);
            assert!(!outcome.clean());
            assert_eq!(link.log.iter().filter(|l| **l == "fallo").count(), 1);
            assert_eq!(link.log.last(), Some(&"perfil"));
            assert_eq!(outcome.changes, Ok(vec![]));
        }
    }

    #[test]
    fn changed_or_unreadable_profile_is_reported_without_writing() {
        let mut link = Fake::new(&[4, 9]);
        let outcome = run_color(&mut link).unwrap();
        assert!(!outcome.clean());
        assert!(outcome.to_string().contains("ATENCIÓN"));

        let mut link = Fake::new(&[4]);
        let outcome = run_color(&mut link).unwrap();
        assert!(!outcome.clean());
        assert!(outcome.to_string().contains("No se pudo releer"));

        // Si además se cortó el envío, la interfaz cuenta las dos cosas.
        let mut link = Fake::new(&[4]);
        link.fail_at = Some(3);
        let problem = run_color(&mut link).unwrap().problem();
        assert!(problem.contains("desconectado") && problem.contains("No se pudo comprobar"));
    }
}
