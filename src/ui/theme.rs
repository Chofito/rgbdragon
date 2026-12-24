//! Paleta neutra de estudio (obsidiana y titanio) y conversión de color LED a pantalla.

pub const FONT_DISPLAY: &str = "Bahnschrift";
pub const FONT_UI: &str = "Segoe UI";
pub const FONT_SYMBOL: &str = "Segoe UI Symbol";

// Superficies base: neutras para que el único protagonista de color sea el teclado.
pub const BG_APP: u32 = 0x0a0b0d;
pub const BG_RAIL: u32 = 0x0e1013;
pub const BG_BAR: u32 = 0x111317;
pub const BG_STAGE_TOP: u32 = 0x13151a;
pub const BG_STAGE_BOTTOM: u32 = 0x090a0c;
pub const BG_CONTROL: u32 = 0x181b21;
pub const BG_CONTROL_HOVER: u32 = 0x20242c;
pub const BG_SELECTED: u32 = 0x1c2028;

// Bordes y divisores.
pub const BORDER: u32 = 0x242832;
pub const BORDER_SUBTLE: u32 = 0x1b1e25;
pub const BORDER_STRONG: u32 = 0x3b4150;

// Texto con contraste >= 4,5:1 sobre todas las superficies oscuras.
pub const TEXT: u32 = 0xf2f4f7;
pub const TEXT_MUTED: u32 = 0x9ca4b3;
pub const TEXT_DIM: u32 = 0x8790a0;

// Acento neutro de hardware (titanio/blanco cálido) y texto oscuro sobre acento.
pub const ACCENT_NEUTRAL: u32 = 0xe4e7ed;
pub const ACCENT_INK: u32 = 0x0e1014;

// Telemetría discreta (solo puntos LED de estado).
pub const LIVE_DOT: u32 = 0x34d399;
pub const LIVE_BG: u32 = 0x111d19;
pub const LIVE_BORDER: u32 = 0x224a3b;

// Avisos y etiqueta Experimental (ámbar).
pub const AMBER: u32 = 0xf5b84b;
pub const AMBER_BG: u32 = 0x221a0e;
pub const AMBER_BORDER: u32 = 0x5e451d;

// Interruptor apagado.
pub const SWITCH_OFF: u32 = 0x2f3440;

// Teclado físico (carcasa carbón y teclas negras mate como en la referencia).
pub const CHASSIS_TOP: u32 = 0x282b31;
pub const CHASSIS_BOTTOM: u32 = 0x17191d;
pub const CHASSIS_RIM: u32 = 0x3d414a;
pub const CHASSIS_INNER: u32 = 0x111216;
pub const PLATE_BG: u32 = 0x07080a;
pub const PLATE_BORDER: u32 = 0x1a1c22;

pub const KEY_SKIRT: u32 = 0x0f1013;
pub const KEY_TOP_START: u32 = 0x26282e;
pub const KEY_TOP_END: u32 = 0x181a1f;
pub const KEY_FACE_AVG: [u8; 3] = [0x1f, 0x21, 0x26];
pub const KEY_UNLIT_LEGEND: [u8; 3] = [0x94, 0x9b, 0xa8];
const LEGEND_LIFT_TARGET: [u8; 3] = [0xdc, 0xe1, 0xea];

/// Colores calculados para una tecla o la rueda según su LED.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyVisual {
    /// Luz difusa amplia pintada en la placa bajo la tecla (se mezcla con vecinas).
    pub halo_rgba: Option<u32>,
    /// Luz intensa bajo el perímetro de la tecla que rellena los huecos.
    pub core_rgba: Option<u32>,
    /// Color de la leyenda (garantizado legible sobre la cara oscura con cualquier tono).
    pub legend_rgb: u32,
}

pub fn pack_rgb(c: [u8; 3]) -> u32 {
    (u32::from(c[0]) << 16) | (u32::from(c[1]) << 8) | u32::from(c[2])
}

pub fn pack_rgba(c: [u8; 3], alpha: u8) -> u32 {
    (u32::from(c[0]) << 24) | (u32::from(c[1]) << 16) | (u32::from(c[2]) << 8) | u32::from(alpha)
}

/// Luminancia relativa sRGB (WCAG 2.1).
pub fn relative_luminance(c: [u8; 3]) -> f32 {
    let lin = |v: u8| {
        let s = f32::from(v) / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
}

/// Relación de contraste WCAG entre dos colores RGB.
pub fn contrast_ratio(a: [u8; 3], b: [u8; 3]) -> f32 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

fn mix_rgb(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let lerp = |x: u8, y: u8| {
        (f32::from(x) + (f32::from(y) - f32::from(x)) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    [lerp(a[0], b[0]), lerp(a[1], b[1]), lerp(a[2], b[2])]
}

/// Garantiza al menos `min_ratio` de contraste mezclando hacia gris claro según luminancia.
fn ensure_contrast(color: [u8; 3], bg: [u8; 3], min_ratio: f32) -> [u8; 3] {
    if contrast_ratio(color, bg) >= min_ratio {
        return color;
    }
    let mut lo = 0.0_f32;
    let mut hi = 1.0_f32;
    for _ in 0..10 {
        let mid = (lo + hi) * 0.5;
        let candidate = mix_rgb(color, LEGEND_LIFT_TARGET, mid);
        if contrast_ratio(candidate, bg) >= min_ratio {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    mix_rgb(color, LEGEND_LIFT_TARGET, hi)
}

/// Sube el brillo del LED para pantalla conservando el tono: escala por `(m/255)^0.5 / (m/255)`.
/// Devuelve `None` si el LED está completamente apagado (`[0, 0, 0]`).
pub fn boost_led(raw: [u8; 3]) -> Option<[u8; 3]> {
    let max = raw[0].max(raw[1]).max(raw[2]);
    if max == 0 {
        return None;
    }
    let norm = f32::from(max) / 255.0;
    let scale = norm.sqrt() / norm;
    Some([
        (f32::from(raw[0]) * scale).round().clamp(0.0, 255.0) as u8,
        (f32::from(raw[1]) * scale).round().clamp(0.0, 255.0) as u8,
        (f32::from(raw[2]) * scale).round().clamp(0.0, 255.0) as u8,
    ])
}

/// Calcula las capas de luz bajo la placa y el color legible de la leyenda.
pub fn key_visual(raw: [u8; 3]) -> KeyVisual {
    let Some(boosted) = boost_led(raw) else {
        return KeyVisual {
            halo_rgba: None,
            core_rgba: None,
            legend_rgb: pack_rgb(KEY_UNLIT_LEGEND),
        };
    };

    let max_boosted = boosted[0].max(boosted[1]).max(boosted[2]);
    let intensity = f32::from(max_boosted) / 255.0;
    let halo_alpha = ((0.18 + 0.30 * intensity) * 255.0)
        .round()
        .clamp(36.0, 128.0) as u8;
    let core_alpha = ((0.55 + 0.42 * intensity) * 255.0)
        .round()
        .clamp(130.0, 248.0) as u8;

    let legend = ensure_contrast(boosted, KEY_FACE_AVG, 4.7);

    KeyVisual {
        halo_rgba: Some(pack_rgba(boosted, halo_alpha)),
        core_rgba: Some(pack_rgba(boosted, core_alpha)),
        legend_rgb: pack_rgb(legend),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unpack_rgb(hex: u32) -> [u8; 3] {
        [
            ((hex >> 16) & 0xff) as u8,
            ((hex >> 8) & 0xff) as u8,
            (hex & 0xff) as u8,
        ]
    }

    #[test]
    fn off_led_returns_dark_key_with_readable_gray_legend() {
        assert_eq!(boost_led([0, 0, 0]), None);
        let vis = key_visual([0, 0, 0]);
        assert_eq!(vis.halo_rgba, None);
        assert_eq!(vis.core_rgba, None);
        assert_eq!(vis.legend_rgb, pack_rgb(KEY_UNLIT_LEGEND));
        assert!(contrast_ratio(unpack_rgb(vis.legend_rgb), KEY_FACE_AVG) >= 4.5);
    }

    #[test]
    fn dim_led_becomes_perceivable_and_preserves_hue() {
        let boosted = boost_led([13, 0, 0]).expect("el LED está encendido");
        assert!((55..=62).contains(&boosted[0]), "got {boosted:?}");
        assert_eq!(boosted[1], 0);
        assert_eq!(boosted[2], 0);

        let mixed = boost_led([64, 32, 0]).expect("el LED está encendido");
        assert!((f32::from(mixed[0]) / f32::from(mixed[1]) - 2.0).abs() < 0.05);
        assert_eq!(mixed[2], 0);
    }

    #[test]
    fn full_brightness_stays_at_255_and_emits_under_plate_light() {
        assert_eq!(boost_led([255, 128, 0]), Some([255, 128, 0]));
        let vis = key_visual([0, 255, 128]);
        assert!(vis.halo_rgba.is_some());
        assert!(vis.core_rgba.is_some());
        assert_eq!(vis.legend_rgb, 0x00ff80);
    }

    #[test]
    fn legend_meets_contrast_for_every_dim_and_saturated_color() {
        let samples = [
            [0, 0, 0],
            [0, 0, 13],
            [0, 0, 150],
            [0, 0, 255],
            [13, 0, 0],
            [150, 0, 0],
            [0, 40, 0],
            [60, 0, 120],
            [255, 255, 255],
        ];
        for raw in samples {
            let vis = key_visual(raw);
            let ratio = contrast_ratio(unpack_rgb(vis.legend_rgb), KEY_FACE_AVG);
            assert!(ratio >= 4.5, "contraste bajo ({ratio:.2}) para {raw:?}");
        }
    }
}
