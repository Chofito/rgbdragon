//! Posición de cada zona de luz y el código físico de su tecla.
//! Índices y coordenadas de Layout.swift (A7ALABS, MIT), llevados a 16 columnas y 6 filas.
//! Los códigos son los de Windows (set 1). No dependen del idioma del teclado.

pub const COLUMNS: usize = 16;
pub const ROWS: usize = 6;

pub struct Key {
    pub slot: usize,
    /// 0xE0 en el byte alto para las teclas extendidas. 0 si Windows no la anuncia.
    scan: u16,
    pub column: usize,
    /// 0 es la fila de Esc.
    pub row: usize,
}

const fn key(slot: usize, scan: u16, column: usize, row: usize) -> Key {
    Key {
        slot,
        scan,
        column,
        row,
    }
}

#[rustfmt::skip]
pub const KEYS: [Key; 82] = [
    key(0, 0x01, 0, 0), // Esc
    key(12, 0x3b, 2, 0), // F1
    key(18, 0x3c, 3, 0), // F2
    key(24, 0x3d, 4, 0), // F3
    key(30, 0x3e, 5, 0), // F4
    key(36, 0x3f, 6, 0), // F5
    key(42, 0x40, 7, 0), // F6
    key(48, 0x41, 8, 0), // F7
    key(54, 0x42, 9, 0), // F8
    key(60, 0x43, 11, 0), // F9
    key(66, 0x44, 12, 0), // F10
    key(72, 0x57, 13, 0), // F11
    key(78, 0x58, 14, 0), // F12
    key(90, 0x00, 15, 0), // Knob
    key(1, 0x29, 0, 1), // `
    key(7, 0x02, 1, 1), // 1
    key(13, 0x03, 2, 1), // 2
    key(19, 0x04, 3, 1), // 3
    key(25, 0x05, 4, 1), // 4
    key(31, 0x06, 5, 1), // 5
    key(37, 0x07, 6, 1), // 6
    key(43, 0x08, 7, 1), // 7
    key(49, 0x09, 8, 1), // 8
    key(55, 0x0a, 9, 1), // 9
    key(61, 0x0b, 10, 1), // 0
    key(67, 0x0c, 11, 1), // -
    key(73, 0x0d, 12, 1), // =
    key(79, 0x0e, 13, 1), // Backspace
    key(91, 0xe052, 15, 1), // Insert
    key(2, 0x0f, 0, 2), // Tab
    key(8, 0x10, 1, 2), // Q
    key(14, 0x11, 2, 2), // W
    key(20, 0x12, 3, 2), // E
    key(26, 0x13, 4, 2), // R
    key(32, 0x14, 5, 2), // T
    key(38, 0x15, 6, 2), // Y
    key(44, 0x16, 7, 2), // U
    key(50, 0x17, 8, 2), // I
    key(56, 0x18, 9, 2), // O
    key(62, 0x19, 10, 2), // P
    key(68, 0x1a, 11, 2), // [
    key(74, 0x1b, 12, 2), // ]
    key(80, 0x2b, 13, 2), // \
    key(92, 0xe053, 15, 2), // Delete
    key(3, 0x3a, 0, 3), // CapsLock
    key(9, 0x1e, 2, 3), // A
    key(15, 0x1f, 3, 3), // S
    key(21, 0x20, 4, 3), // D
    key(27, 0x21, 5, 3), // F
    key(33, 0x22, 6, 3), // G
    key(39, 0x23, 7, 3), // H
    key(45, 0x24, 8, 3), // J
    key(51, 0x25, 9, 3), // K
    key(57, 0x26, 9, 3), // L
    key(63, 0x27, 10, 3), // ;
    key(69, 0x28, 11, 3), // '
    key(81, 0x1c, 13, 3), // Enter
    key(93, 0xe049, 15, 3), // PgUp
    key(4, 0x2a, 1, 4), // LShift
    key(10, 0x2c, 2, 4), // Z
    key(16, 0x2d, 3, 4), // X
    key(22, 0x2e, 4, 4), // C
    key(28, 0x2f, 5, 4), // V
    key(34, 0x30, 6, 4), // B
    key(40, 0x31, 7, 4), // N
    key(46, 0x32, 8, 4), // M
    key(52, 0x33, 9, 4), // ,
    key(58, 0x34, 10, 4), // .
    key(64, 0x35, 11, 4), // /
    key(82, 0x36, 12, 4), // RShift
    key(88, 0xe048, 14, 4), // Up
    key(94, 0xe051, 15, 4), // PgDn
    key(5, 0x1d, 0, 5), // LCtrl
    key(11, 0xe05b, 1, 5), // LWin
    key(17, 0x38, 3, 5), // LAlt
    key(35, 0x39, 6, 5), // Space
    key(53, 0xe038, 10, 5), // RAlt
    key(59, 0x00, 11, 5), // FN
    key(65, 0xe01d, 12, 5), // RCtrl
    key(83, 0xe04b, 13, 5), // Left
    key(89, 0xe050, 14, 5), // Down
    key(95, 0xe04d, 15, 5), // Right
];

/// Forma y sitio de cada tecla, para dibujar el teclado. La unidad es el ancho de una tecla
/// normal, con el origen en la esquina superior izquierda de Esc. Sale de fotos de la unidad
/// probada, con distribución de Estados Unidos.
pub struct Cap {
    /// Su color es `lights[slot]`.
    pub slot: usize,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub label: &'static str,
}

const fn cap(slot: usize, x: f32, y: f32, width: f32, label: &'static str) -> Cap {
    Cap {
        slot,
        x,
        y,
        width,
        label,
    }
}

/// Ancho y alto totales de `CAPS` y `KNOB`.
pub const BOARD: (f32, f32) = (16.5, 6.32);
/// La rueda. Su luz es un anillo.
pub const KNOB: Cap = cap(90, 15.5, 0.0, 1.0, "");

/// Todas las teclas, sin la rueda. Miden 1 de alto.
#[rustfmt::skip]
pub const CAPS: [Cap; 81] = [
    cap(0, 0.0, 0.0, 1.0, "Esc"),
    cap(12, 2.0, 0.0, 1.0, "F1"),
    cap(18, 3.0, 0.0, 1.0, "F2"),
    cap(24, 4.0, 0.0, 1.0, "F3"),
    cap(30, 5.0, 0.0, 1.0, "F4"),
    cap(36, 6.5, 0.0, 1.0, "F5"),
    cap(42, 7.5, 0.0, 1.0, "F6"),
    cap(48, 8.5, 0.0, 1.0, "F7"),
    cap(54, 9.5, 0.0, 1.0, "F8"),
    cap(60, 11.0, 0.0, 1.0, "F9"),
    cap(66, 12.0, 0.0, 1.0, "F10"),
    cap(72, 13.0, 0.0, 1.0, "F11"),
    cap(78, 14.0, 0.0, 1.0, "F12"),
    cap(1, 0.0, 1.2, 1.0, "` ~"),
    cap(7, 1.0, 1.2, 1.0, "1 !"),
    cap(13, 2.0, 1.2, 1.0, "2 @"),
    cap(19, 3.0, 1.2, 1.0, "3 #"),
    cap(25, 4.0, 1.2, 1.0, "4 $"),
    cap(31, 5.0, 1.2, 1.0, "5 %"),
    cap(37, 6.0, 1.2, 1.0, "6 ^"),
    cap(43, 7.0, 1.2, 1.0, "7 &"),
    cap(49, 8.0, 1.2, 1.0, "8 *"),
    cap(55, 9.0, 1.2, 1.0, "9 ("),
    cap(61, 10.0, 1.2, 1.0, "0 )"),
    cap(67, 11.0, 1.2, 1.0, "- _"),
    cap(73, 12.0, 1.2, 1.0, "= +"),
    cap(79, 13.0, 1.2, 2.0, "←"),
    cap(91, 15.5, 1.2, 1.0, "Ins"),
    cap(2, 0.0, 2.2, 1.5, "Tab"),
    cap(8, 1.5, 2.2, 1.0, "Q"),
    cap(14, 2.5, 2.2, 1.0, "W"),
    cap(20, 3.5, 2.2, 1.0, "E"),
    cap(26, 4.5, 2.2, 1.0, "R"),
    cap(32, 5.5, 2.2, 1.0, "T"),
    cap(38, 6.5, 2.2, 1.0, "Y"),
    cap(44, 7.5, 2.2, 1.0, "U"),
    cap(50, 8.5, 2.2, 1.0, "I"),
    cap(56, 9.5, 2.2, 1.0, "O"),
    cap(62, 10.5, 2.2, 1.0, "P"),
    cap(68, 11.5, 2.2, 1.0, "[ {"),
    cap(74, 12.5, 2.2, 1.0, "] }"),
    cap(80, 13.5, 2.2, 1.5, "\\ |"),
    cap(92, 15.5, 2.2, 1.0, "Del"),
    cap(3, 0.0, 3.2, 1.75, "CapsLk"),
    cap(9, 1.75, 3.2, 1.0, "A"),
    cap(15, 2.75, 3.2, 1.0, "S"),
    cap(21, 3.75, 3.2, 1.0, "D"),
    cap(27, 4.75, 3.2, 1.0, "F"),
    cap(33, 5.75, 3.2, 1.0, "G"),
    cap(39, 6.75, 3.2, 1.0, "H"),
    cap(45, 7.75, 3.2, 1.0, "J"),
    cap(51, 8.75, 3.2, 1.0, "K"),
    cap(57, 9.75, 3.2, 1.0, "L"),
    cap(63, 10.75, 3.2, 1.0, "; :"),
    cap(69, 11.75, 3.2, 1.0, "' \""),
    cap(81, 12.75, 3.2, 2.25, "↵"),
    cap(93, 15.5, 3.2, 1.0, "PgUp"),
    cap(4, 0.0, 4.2, 2.25, "Shift"),
    cap(10, 2.25, 4.2, 1.0, "Z"),
    cap(16, 3.25, 4.2, 1.0, "X"),
    cap(22, 4.25, 4.2, 1.0, "C"),
    cap(28, 5.25, 4.2, 1.0, "V"),
    cap(34, 6.25, 4.2, 1.0, "B"),
    cap(40, 7.25, 4.2, 1.0, "N"),
    cap(46, 8.25, 4.2, 1.0, "M"),
    cap(52, 9.25, 4.2, 1.0, ", <"),
    cap(58, 10.25, 4.2, 1.0, ". >"),
    cap(64, 11.25, 4.2, 1.0, "/ ?"),
    cap(82, 12.25, 4.2, 1.75, "Shift"),
    cap(5, 0.0, 5.2, 1.25, "Ctrl"),
    cap(11, 1.25, 5.2, 1.25, "Win"),
    cap(17, 2.5, 5.2, 1.25, "Alt"),
    cap(35, 3.75, 5.2, 6.25, ""),
    cap(53, 10.0, 5.2, 1.0, "Alt"),
    cap(59, 11.0, 5.2, 1.0, "Fn"),
    cap(65, 12.0, 5.2, 1.0, "Ctrl"),
    cap(94, 15.5, 4.2, 1.0, "PgDn"),
    cap(88, 14.25, 4.32, 1.0, "↑"),
    cap(83, 13.25, 5.32, 1.0, "←"),
    cap(89, 14.25, 5.32, 1.0, "↓"),
    cap(95, 15.25, 5.32, 1.0, "→"),
];

pub fn slot(make: u16, extended: bool) -> Option<usize> {
    let scan = if extended { 0xe000 | make } else { make };
    KEYS.iter()
        .find(|k| k.scan != 0 && k.scan == scan)
        .map(|k| k.slot)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lighting;

    #[test]
    fn map_covers_exactly_the_lit_slots() {
        let lit = lighting::live_pixels([[1; 3]; 96]);
        for (slot, pixel) in lit.iter().enumerate() {
            let known = KEYS.iter().filter(|k| k.slot == slot).count();
            assert_eq!(known, usize::from(*pixel != [0; 3]), "{slot}");
        }
        assert!(KEYS.iter().all(|k| k.column < COLUMNS && k.row < ROWS));
    }

    #[test]
    fn drawing_covers_every_light_without_overlaps() {
        let caps: Vec<&Cap> = CAPS.iter().chain([&KNOB]).collect();
        for key in &KEYS {
            let found = caps.iter().filter(|c| c.slot == key.slot).count();
            assert_eq!(found, 1, "{}", key.slot);
        }
        for (i, a) in caps.iter().enumerate() {
            assert!(
                a.x + a.width <= BOARD.0 && a.y + 1.0 <= BOARD.1,
                "{}",
                a.slot
            );
            for b in &caps[i + 1..] {
                let apart = a.x + a.width <= b.x
                    || b.x + b.width <= a.x
                    || a.y + 1.0 <= b.y
                    || b.y + 1.0 <= a.y;
                assert!(apart, "{} y {}", a.slot, b.slot);
            }
        }
    }

    #[test]
    fn physical_codes_find_their_light() {
        assert_eq!(slot(0x01, false), Some(0)); // Esc
        assert_eq!(slot(0x26, false), Some(57)); // L
        assert_eq!(slot(0x1d, false), Some(5)); // Ctrl izquierdo
        assert_eq!(slot(0x1d, true), Some(65)); // Ctrl derecho
        assert_eq!(slot(0x48, true), Some(88)); // Flecha arriba
        // Mayúsculas ficticias que acompañan a algunas teclas extendidas.
        assert_eq!(slot(0x2a, true), None);
        assert_eq!(slot(0, false), None);
    }
}
