//! Comparación de hipótesis fuera del binario. Véanse fuentes en INVESTIGATION.md.
//! El prefijo contiene el ID, sin el byte de comprobación final.

fn sums(prefix: &[u8; 19]) -> (u8, u8) {
    let swift = prefix[..18].iter().copied().fold(0u8, u8::wrapping_add);
    (swift, swift.wrapping_add(prefix[18]))
}

#[test]
fn short_frames_do_not_distinguish_the_two_rules() {
    // Consultas derivadas de Keyboard.swift, sin enviarlas. Comandos decimales.
    for (cmd, expected) in [(7, 0x1b), (5, 0x19), (68, 0x58), (73, 0x5d)] {
        let mut prefix = [0u8; 19];
        prefix[..3].copy_from_slice(&[0x13, cmd, 1]);
        assert_eq!(sums(&prefix), (expected, expected));
    }
}

#[test]
fn a_nonzero_fourteenth_data_byte_changes_only_one_sum() {
    // Vector aritmético sintético con desbordamiento. No es un comando HID.
    let mut prefix = [0; 19];
    prefix[17] = 255;
    prefix[18] = 1;
    assert_eq!(sums(&prefix), (255, 0));
}

#[test]
fn a_full_block_must_include_the_last_partial_chunk() {
    for (len, count, last) in [(128, 10, 2), (420, 30, 14)] {
        let block = vec![0u8; len];
        let mut chunks = block.chunks(14);
        assert_eq!(chunks.len(), count);
        assert_eq!(chunks.next_back().unwrap().len(), last);
    }
}

#[test]
fn received_sums_on_the_owners_unit_include_the_last_data_byte() {
    // Fase 2B, perfil BA leído por 2.4 GHz. Fragmentos con p[18] distinto de cero
    // y la suma que envió el receptor. No prueba la regla de transmisión.
    let observed: [(u8, u8, [u8; 14]); 5] = [
        (
            4,
            0x33,
            [
                0xff, 0xff, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47,
            ],
        ),
        (
            5,
            0x81,
            [
                0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47,
            ],
        ),
        (
            6,
            0x82,
            [
                0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47,
            ],
        ),
        (
            7,
            0x89,
            [
                0x07, 0x47, 0x07, 0x47, 0x07, 0x44, 0x07, 0x44, 0x07, 0x44, 0x07, 0x44, 0x07, 0x44,
            ],
        ),
        (
            8,
            0x35,
            [
                0x07, 0x44, 0x07, 0x44, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04,
            ],
        ),
    ];
    for (index, sum, data) in observed {
        let mut prefix = [0u8; 19];
        prefix[..5].copy_from_slice(&[0x13, 0x44, 10, index, 14]);
        prefix[5..].copy_from_slice(&data);
        let (short, full) = sums(&prefix);
        assert_eq!(full, sum);
        assert_ne!(short, sum);
    }
}
