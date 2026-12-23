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
