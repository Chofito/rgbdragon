//! Prueba acotada de color temporal por USB para la variante BA.
//! Cabecera y orden RGB contrastados con Steammaker212 y Nicx-ARG, véase INVESTIGATION.md.
//! Este módulo no contiene ninguna operación que escriba el perfil.
use crate::device::Route;
use crate::lighting;
use crate::profile::{self, Profile};
use crate::protocol::{self, Answer, Request};
use std::fmt;
use std::time::Duration;

/// Observado el 23 de diciembre de 2026 en la primera prueba real.
pub const WARNING: &str = "AVISO. No escribas hasta que termine el comando. En esta unidad una tecla se quedó repitiendo al volver el efecto normal.";
pub const MAX_FRAMES: u32 = 30;
pub const WINDOW: Duration = Duration::from_secs(3);
const PERIOD: Duration = Duration::from_millis(100);
// Una variante cercana dejó de mostrar color por encima de unos 15 cuadros/s.
const MIN_GAP: Duration = Duration::from_millis(70);
const SETTLE: Duration = Duration::from_secs(1);

const HEADER: [u8; 8] = [6, 8, 0, 0, 1, 0, 0x7a, 1];
const SLOTS_END: usize = HEADER.len() + 96 * 3;

/// Único informe de color que puede salir de la CLI. Sin campos editables.
pub struct Frame([u8; 520]);

impl Frame {
    fn uniform(rgb: [u8; 3]) -> Self {
        let mut bytes = [0; 520];
        bytes[..8].copy_from_slice(&HEADER);
        let slots = bytes[8..].as_chunks_mut::<3>().0;
        slots[..126].copy_from_slice(&lighting::live_pixels(rgb));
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

/// Color y respaldo USB verificados antes de buscar el teclado.
pub struct Plan {
    pub frame: Frame,
    expected: Profile,
}

impl Plan {
    pub fn new(color: &str, expected: Profile) -> Result<Self, String> {
        if expected.integrity != "usb-5aa5" {
            return Err("La prueba requiere un respaldo tomado por USB.".into());
        }
        Ok(Self {
            frame: Frame::uniform(lighting::parse_rgb(color)?),
            expected,
        })
    }
}

pub trait Link {
    fn ask(&mut self, req: Request) -> Result<Vec<u8>, String>;
    /// Envía el cuadro del plan una vez, sin reintentos.
    fn show(&mut self) -> Result<(), String>;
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

fn stream(link: &mut impl Link) -> (u32, Option<String>) {
    let start = link.clock();
    let mut frames = 0;
    while frames < MAX_FRAMES && link.clock().saturating_sub(start) < WINDOW {
        let before = link.clock();
        if let Err(e) = link.show() {
            return (frames, Some(e));
        }
        frames += 1;
        let spent = link.clock().saturating_sub(before);
        if let Err(e) = link.pause(gap(spent)) {
            return (frames, Some(e));
        }
    }
    (frames, None)
}

/// Identidad BA, perfil igual al respaldo, cuadros y relectura. Todo en la misma sesión.
pub fn run(link: &mut impl Link, plan: &Plan) -> Result<Outcome, String> {
    let before = read(link).map_err(|e| format!("{e} Sin enviar color."))?;
    let differences = plan.expected.differences(&before);
    if !differences.is_empty() {
        return Err(format!(
            "El perfil actual difiere del respaldo: {differences:02X?}. Sin enviar color."
        ));
    }
    link.pause(SETTLE)?;
    let start = link.clock();
    let (frames, stopped) = stream(link);
    let elapsed = link.clock().saturating_sub(start);
    // Dejar que vuelva su efecto y releer, también tras un envío fallido.
    let changes = link
        .pause(SETTLE)
        .and_then(|()| read(link))
        .map(|after| before.differences(&after));
    Ok(Outcome {
        frames,
        elapsed,
        stopped,
        changes,
    })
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
        "Con --confirm: identidad BA, perfil igual al respaldo, hasta {MAX_FRAMES} cuadros en {} s y relectura.",
        WINDOW.as_secs()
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
        Plan::new("#FF0055", profile_with(4)).unwrap()
    }

    struct Fake {
        now: Duration,
        cost: Duration,
        model: u8,
        profiles: Vec<Profile>,
        fail_at: Option<u32>,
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

        fn show(&mut self) -> Result<(), String> {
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
        assert!(Plan::new("#FF0055", radio).is_err());
        assert!(Plan::new("rojo", profile_with(4)).is_err());
    }

    #[test]
    fn full_run_is_bounded_and_rereads_the_profile() {
        let mut link = Fake::new(&[4, 4]);
        let outcome = run(&mut link, &plan()).unwrap();
        assert!(outcome.clean());
        assert_eq!(outcome.frames, MAX_FRAMES);
        assert_eq!(link.log, ["id", "perfil", "color", "id", "perfil"]);
        assert!(link.sent_at.windows(2).all(|w| w[1] - w[0] == PERIOD));
        // El reloj simulado no cuenta las consultas. Dos pausas y 30 periodos.
        assert_eq!(link.now, SETTLE * 2 + PERIOD * MAX_FRAMES);
    }

    #[test]
    fn slow_device_ends_by_time_without_bursts() {
        let mut link = Fake::new(&[4, 4]);
        link.cost = Duration::from_millis(400);
        let outcome = run(&mut link, &plan()).unwrap();
        assert_eq!(outcome.frames, 7);
        assert!(
            link.sent_at
                .windows(2)
                .all(|w| w[1] - w[0] == link.cost + MIN_GAP)
        );
        assert_eq!(gap(Duration::ZERO), PERIOD);
        assert_eq!(gap(Duration::from_secs(9)), MIN_GAP);
    }

    #[test]
    fn no_color_for_other_variant_or_changed_profile() {
        let mut other = Fake::new(&[4, 4]);
        other.model = 0x73;
        assert!(run(&mut other, &plan()).is_err());
        assert_eq!(other.log, ["id"]);

        let mut changed = Fake::new(&[5, 5]);
        assert!(run(&mut changed, &plan()).is_err());
        assert_eq!(changed.log, ["id", "perfil"]);

        let mut silent = Fake::new(&[]);
        assert!(run(&mut silent, &plan()).is_err());
        assert_eq!(silent.log, ["id", "perfil"]);
    }

    #[test]
    fn failed_frame_stops_and_still_reads_the_profile() {
        for failed in [0, 3] {
            let mut link = Fake::new(&[4, 4]);
            link.fail_at = Some(failed);
            let outcome = run(&mut link, &plan()).unwrap();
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
        let outcome = run(&mut link, &plan()).unwrap();
        assert!(!outcome.clean());
        assert!(outcome.to_string().contains("ATENCIÓN"));

        let mut link = Fake::new(&[4]);
        let outcome = run(&mut link, &plan()).unwrap();
        assert!(!outcome.clean());
        assert!(outcome.to_string().contains("No se pudo releer"));
    }
}
