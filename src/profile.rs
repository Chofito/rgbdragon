//! Perfil de iluminación del K673 BA. Las posiciones interpretadas proceden
//! de K673Kit/Keyboard.swift (A7ALABS, MIT). Conservar los 128 bytes íntegros.
use crate::device::Route;
use std::fmt;

pub const BA: [u8; 6] = [3, 0, 0, 0, 0, 0xba];
pub const BLOCK_SIZE: usize = 128;
pub const PACKETS: usize = BLOCK_SIZE.div_ceil(14);

#[derive(Debug, PartialEq, Eq)]
pub struct Profile {
    pub bytes: [u8; BLOCK_SIZE],
    pub integrity: &'static str,
}

impl Profile {
    /// Solo se comparan los bytes del perfil. Metadatos e integridad dependen de la ruta.
    pub fn differences(&self, other: &Self) -> Vec<(usize, u8, u8)> {
        self.bytes
            .iter()
            .zip(&other.bytes)
            .enumerate()
            .filter_map(|(i, (&a, &b))| (a != b).then_some((i, a, b)))
            .collect()
    }
}

pub fn decode(route: Route, raw: &[u8]) -> Result<Profile, String> {
    match route {
        Route::Radio => radio(raw),
        Route::Usb => {
            if raw.len() != 520
                || raw[..8] != [6, 0x84, 0, 0, 1, 0, 128, 0]
                || raw[134..136] != [0x5a, 0xa5]
            {
                return Err("Cabecera, tamaño o marcador USB de perfil inválido.".into());
            }
            let mut bytes = [0; BLOCK_SIZE];
            bytes.copy_from_slice(&raw[8..136]);
            Ok(Profile {
                bytes,
                integrity: "usb-5aa5",
            })
        }
    }
}

fn radio(raw: &[u8]) -> Result<Profile, String> {
    if raw.len() != PACKETS * 20 {
        return Err("Perfil de radio incompleto.".into());
    }
    let mut bytes = [0; BLOCK_SIZE];
    let mut seen = [false; PACKETS];
    // Contrastar las dos fórmulas de RX sin cambiar ninguna petición ni inferir TX.
    let (mut short, mut full) = (true, true);
    for packet in raw.as_chunks::<20>().0 {
        let i = usize::from(packet[3]);
        if packet[..3] != [0x13, 0x44, PACKETS as u8] || i >= PACKETS || seen[i] {
            return Err("Comando, total o índice de perfil inválido o duplicado.".into());
        }
        let offset = i * 14;
        let len = (BLOCK_SIZE - offset).min(14);
        if usize::from(packet[4]) != len {
            return Err("Longitud de fragmento de perfil inválida.".into());
        }
        let sum = packet[..18].iter().copied().fold(0u8, u8::wrapping_add);
        short &= sum == packet[19];
        full &= sum.wrapping_add(packet[18]) == packet[19];
        if !short && !full {
            return Err("Suma de recepción inválida o incoherente entre fragmentos.".into());
        }
        bytes[offset..offset + len].copy_from_slice(&packet[5..5 + len]);
        seen[i] = true;
    }
    // Diez índices únicos dentro del intervalo cubren todo el bloque.
    let integrity = match (short, full) {
        (true, true) => "rx-undetermined",
        (true, false) => "rx-0..17",
        (false, true) => "rx-0..18",
        _ => unreachable!(),
    };
    Ok(Profile { bytes, integrity })
}

const EFFECTS: [&str; 20] = [
    "Off",
    "Steady",
    "Breathing",
    "Rainbow",
    "Flash away",
    "Raindrops",
    "Rainbow wheel",
    "Ripples",
    "Stars twinkle",
    "Shadow disappear",
    "Retro snake",
    "Neon stream",
    "Reaction",
    "Sine wave",
    "Retinue scanning",
    "Rotating windmill",
    "Colorful waterfall",
    "Blossoming",
    "Rotating storm",
    "Custom",
];

fn level(value: u8) -> String {
    if value <= 4 {
        format!("{value}/4")
    } else {
        format!("desconocido (byte {value:02X})")
    }
}

impl fmt::Display for Profile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let id = usize::from(self.bytes[10]);
        let name = EFFECTS.get(id).unwrap_or(&"sin identificar");
        writeln!(f, "Perfil BA · 128 bytes · {}", self.integrity)?;
        writeln!(f, "Bytes finales [126..127]: {:02X?}", &self.bytes[126..])?;
        writeln!(f, "Efecto según A7ALABS: {name} (ID {id})")?;
        match id {
            0 => writeln!(f, "Iluminación apagada.")?,
            1..=18 => {
                let offset = 56 + 2 * id;
                writeln!(f, "Brillo: {}", level(self.bytes[offset]))?;
                if id != 1 {
                    writeln!(f, "Velocidad: {}", level(self.bytes[offset + 1] >> 4))?;
                }
                if self.bytes[offset + 1] & 0xf == 7 && !matches!(id, 3 | 15 | 16 | 17) {
                    writeln!(f, "Selector de color según A7ALABS: multicolor.")?;
                }
            }
            19 => writeln!(f, "Brillo personalizado: {}", level(self.bytes[117]))?,
            _ => writeln!(f, "Brillo y velocidad sin interpretar para este ID.")?,
        }
        let different: Vec<_> = [(9, 1), (10, 21), (59, 0x47)]
            .into_iter()
            .filter_map(|(index, value)| (self.bytes[index] != value).then_some(index))
            .collect();
        if different.is_empty() {
            writeln!(
                f,
                "Coinciden los tres campos del modo Live de Nicx-ARG. No demuestra transmisión activa."
            )?;
        } else {
            writeln!(
                f,
                "Posiciones que difieren del patrón Live USB de Nicx-ARG: {different:?}."
            )?;
        }
        match self.bytes[24] {
            0 => f.write_str("Reposo de iluminación desactivado según A7ALABS."),
            v => write!(f, "Reposo según A7ALABS: {} s.", u16::from(v) * 30),
        }
    }
}

#[cfg(test)]
pub fn simulated_radio(bytes: &[u8; 128], full: bool) -> Vec<u8> {
    let mut raw = vec![];
    for (index, chunk) in bytes.chunks(14).enumerate() {
        let mut p = [0u8; 20];
        p[..5].copy_from_slice(&[0x13, 0x44, 10, index as u8, chunk.len() as u8]);
        p[5..5 + chunk.len()].copy_from_slice(chunk);
        p[19] = p[..if full { 19 } else { 18 }]
            .iter()
            .copied()
            .fold(0u8, u8::wrapping_add);
        raw.extend_from_slice(&p);
    }
    raw
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_fragments_with_one_consistent_sum() {
        let bytes = std::array::from_fn(|i| i as u8);
        for full in [false, true] {
            let mut raw = simulated_radio(&bytes, full);
            raw.rotate_right(20);
            let got = decode(Route::Radio, &raw).unwrap();
            assert_eq!(got.bytes, bytes);
            assert_eq!(got.integrity, if full { "rx-0..18" } else { "rx-0..17" });
        }
        let mut mixed = simulated_radio(&bytes, false);
        mixed[..20].copy_from_slice(&simulated_radio(&bytes, true)[..20]);
        assert!(decode(Route::Radio, &mixed).is_err());
        let zero = simulated_radio(&[0; 128], false);
        assert_eq!(
            decode(Route::Radio, &zero).unwrap().integrity,
            "rx-undetermined"
        );
    }

    #[test]
    fn fail_closed_on_bad_profile_packets() {
        let raw = simulated_radio(&[1; 128], true);
        for n in 0..raw.len() {
            assert!(radio(&raw[..n]).is_err());
        }
        for (index, changed) in [
            (0, 6),
            (1, 4),
            (2, 0x8a),
            (2, 9),
            (3, 10),
            (23, 0),
            (4, 15),
            (184, 3),
            (18, 2),
            (19, 0),
        ] {
            let mut bad = raw.clone();
            bad[index] = changed;
            assert!(radio(&bad).is_err());
        }
    }

    #[test]
    fn usb_marker_at_end_of_profile_not_end_of_report() {
        let mut data = [0u8; 520];
        data[..8].copy_from_slice(&[6, 0x84, 0, 0, 1, 0, 128, 0]);
        data[518..].copy_from_slice(&[0x5a, 0xa5]);
        assert!(decode(Route::Usb, &data).is_err());
        data[134..136].copy_from_slice(&[0x5a, 0xa5]);
        assert!(decode(Route::Usb, &data).is_ok());
        assert!(decode(Route::Usb, &data[..519]).is_err());
        data[1] = 4;
        assert!(decode(Route::Usb, &data).is_err());
    }

    #[test]
    fn compare_backups_keeps_unknown_offsets_and_ignores_route_metadata() {
        let mut rf = Profile {
            bytes: [0; BLOCK_SIZE],
            integrity: "rx-0..18",
        };
        let usb = Profile {
            bytes: rf.bytes,
            integrity: "usb-5aa5",
        };
        assert!(rf.differences(&usb).is_empty());
        rf.bytes[14] = 1;
        assert_eq!(rf.differences(&usb), [(14, 1, 0)]);
        assert_eq!(usb.differences(&rf), [(14, 0, 1)]);
        rf.bytes[0] = 2;
        rf.bytes[127] = 3;
        assert_eq!(rf.differences(&usb), [(0, 2, 0), (14, 1, 0), (127, 3, 0)]);
    }

    #[test]
    fn reaction_matches_the_observed_lighting_fields() {
        let mut p = Profile {
            bytes: [0; BLOCK_SIZE],
            integrity: "test",
        };
        p.bytes[10] = 12;
        p.bytes[24] = 6;
        p.bytes[59] = 0x47;
        p.bytes[80] = 4;
        p.bytes[81] = 0x47;
        let output = p.to_string();
        for msg in [
            "Reaction",
            "Brillo: 4/4",
            "Velocidad: 4/4",
            "multicolor",
            "180 s",
            "[9, 10]",
        ] {
            assert!(output.contains(msg));
        }
    }

    #[test]
    fn compare_live_pattern_without_assuming_activity() {
        let mut p = Profile {
            bytes: [0; 128],
            integrity: "test",
        };
        assert!(p.to_string().contains("[9, 10, 59]"));
        p.bytes[9] = 1;
        p.bytes[10] = 21;
        assert!(p.to_string().contains("[59]"));
        p.bytes[59] = 0x47;
        assert!(p.to_string().contains("No demuestra transmisión activa"));
        assert!(p.to_string().contains("sin identificar"));
    }

    #[test]
    fn unknown_effect_and_levels_are_not_guessed() {
        let mut p = Profile {
            bytes: [255; 128],
            integrity: "test",
        };
        assert!(p.to_string().contains("sin identificar"));
        p.bytes[10] = 19;
        p.bytes[117] = 3;
        assert!(p.to_string().contains("3/4"));
        p.bytes[10] = 1;
        assert!(p.to_string().contains("desconocido"));
        p.bytes[10] = 3;
        p.bytes[62] = 4;
        p.bytes[63] = 0x27;
        assert!(p.to_string().contains("4/4"));
        assert!(p.to_string().contains("2/4"));
    }
}
