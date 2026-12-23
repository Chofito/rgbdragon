//! Simulación de Steady y del mapa de K673Kit (A7ALABS, MIT).
//! No se construyen paquetes ni se importan funciones de transporte.

#[derive(Clone, PartialEq, Eq)]
struct Lighting {
    profile: [u8; 128],
    palette: [u8; 420],
}

fn parse_rgb(text: &str) -> Result<[u8; 3], &'static str> {
    let digits = text.strip_prefix('#').unwrap_or(text);
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Se esperaba un color RGB de seis dígitos hexadecimales, p. ej. #FF0055.");
    }
    let rgb = u32::from_str_radix(digits, 16).map_err(|_| "RGB inválido")?;
    let [_, r, g, b] = rgb.to_be_bytes();
    Ok([r, g, b])
}

impl Lighting {
    // Datos ficticios para ejercitar un cambio desde Rainbow. Nunca son un respaldo.
    fn demo() -> Self {
        let mut profile = [0; 128];
        profile[10] = 3;
        profile[58] = 2;
        profile[59] = 0x27;
        Self {
            profile,
            palette: [0; 420],
        }
    }

    fn steady(&self, rgb: [u8; 3]) -> Result<Self, &'static str> {
        match self.profile[58] {
            1..=4 => (),
            0 => return Err("Steady tiene brillo cero. No se subirá automáticamente."),
            _ => return Err("Brillo de Steady fuera de rango."),
        }
        let mut next = self.clone();
        next.palette[21..24].copy_from_slice(&rgb);
        next.profile[9] = 0;
        next.profile[10] = 1;
        next.profile[59] &= 0xf0;
        Ok(next)
    }
}

pub fn dry_run(text: &str) -> Result<(), &'static str> {
    let rgb = parse_rgb(text)?;
    let before = Lighting::demo();
    let after = before.steady(rgb)?;
    println!("SIMULACIÓN · datos ficticios · sin acceso HID");
    println!(
        "Rainbow → Steady #{:02X}{:02X}{:02X} · brillo sin cambios ({}/4)",
        rgb[0], rgb[1], rgb[2], after.profile[58]
    );
    diff("Paleta", &before.palette, &after.palette);
    diff("Perfil", &before.profile, &after.profile);
    println!("0 informes enviados. El teclado sigue igual.");
    Ok(())
}

// Complemento del conjunto de índices de Layout.swift, incluido el anillo (90).
// La hipótesis USB usa tripletas RGB. No confundir con los tres planos de Custom.
const GAPS: [usize; 14] = [6, 23, 29, 41, 47, 70, 71, 75, 76, 77, 84, 85, 86, 87];

fn live_pixels(rgb: [u8; 3]) -> [[u8; 3]; 126] {
    let mut pixels = [[0; 3]; 126];
    pixels[..96].fill(rgb);
    for index in GAPS {
        pixels[index] = [0; 3];
    }
    pixels
}

/// Un solo cuadro en RAM, sin cabecera HID, temporizador, audio ni perfil.
pub fn preview_live(text: &str) -> Result<(), &'static str> {
    let pixels = live_pixels(parse_rgb(text)?);
    let lit = pixels.iter().filter(|p| **p != [0; 3]).count();
    println!("SIMULACIÓN USB LIVE · hipótesis para la variante 0x73 · sin acceso HID");
    println!(
        "1 cuadro RGB de {} bytes · 82 posiciones asignadas · {lit} con color distinto de negro",
        size_of_val(&pixels)
    );
    for (name, index) in [("Esc", 0), ("F1", 12), ("Rueda", 90)] {
        let [r, g, b] = pixels[index];
        println!("  {name} [{index}] #{r:02X}{g:02X}{b:02X}");
    }
    println!("0 informes enviados. Sin audio ni cambios de perfil.");
    Ok(())
}

fn diff<const N: usize>(label: &str, old: &[u8; N], new: &[u8; N]) {
    if old == new {
        println!("{label} sin cambios. Se omitiría el bloque.");
        return;
    }
    println!(
        "{label} ({N} bytes, {} fragmentos según la referencia)",
        N.div_ceil(14)
    );
    for (i, (a, b)) in old.iter().zip(new).enumerate() {
        if a != b {
            println!("  [{i}] {a:02X} → {b:02X}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_rgb() {
        assert_eq!(parse_rgb("#ff0055"), Ok([255, 0, 85]));
        assert_eq!(parse_rgb("0080FF"), Ok([0, 128, 255]));
        for bad in [
            "", "+fffff", "#ffee", "##123456", "ff00gg", "aaaaé", "00000000",
        ] {
            assert!(parse_rgb(bad).is_err());
        }
    }

    #[test]
    fn preserves_unrelated_data_and_is_idempotent() {
        let mut old = Lighting {
            profile: [0xa5; 128],
            palette: [0x5a; 420],
        };
        old.profile[9] = 1;
        old.profile[10] = 19;
        old.profile[58] = 3;
        old.profile[59] = 0x37;
        let rgb = [0xff, 0, 0x55];
        let next = old.steady(rgb).unwrap();
        let mut expected = old.clone();
        expected.profile[9] = 0;
        expected.profile[10] = 1;
        expected.profile[59] = 0x30;
        expected.palette[21..24].copy_from_slice(&rgb);
        assert_eq!(next.profile, expected.profile);
        assert_eq!(next.palette, expected.palette);
        assert!(next.steady(rgb).unwrap() == next);
    }

    #[test]
    fn does_not_override_zero_or_invalid_brightness() {
        for b in [0, 5, 255] {
            let mut old = Lighting::demo();
            old.profile[58] = b;
            assert!(old.steady([1, 2, 3]).is_err());
        }
    }

    #[test]
    fn live_preview_keeps_unassigned_slots_dark() {
        let rgb = [0xff, 0, 0x55];
        let pixels = live_pixels(rgb);
        assert_eq!(size_of_val(&pixels), 378);
        assert_eq!(pixels.iter().filter(|p| **p == rgb).count(), 82);
        for slot in [0, 12, 35, 53, 59, 81, 90, 95] {
            assert_eq!(pixels[slot], rgb);
        }
        for slot in [6, 23, 70, 85, 96, 125] {
            assert_eq!(pixels[slot], [0; 3]);
        }
        assert_eq!(live_pixels([0; 3]), [[0; 3]; 126]);
    }
}
