//! Lógica pura de la interfaz: textos, disponibilidad de controles y escala del teclado.

use chofikeyboard::control::{Mode, Phase, Settings, Status};
use chofikeyboard::keys::BOARD;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    Lighting,
    About,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatusText {
    pub title: &'static str,
    pub detail: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Controls {
    pub power_on: bool,
    pub power_enabled: bool,
    pub background_enabled: bool,
}

/// Los detalles caben en una sola línea para que nada se mueva al cambiar de fase.
pub fn status_text(status: &Status, mode: Mode) -> StatusText {
    match status.phase {
        // Tras un problema no siempre se sabe cómo quedó el teclado.
        Phase::Off if status.message.is_some() => StatusText {
            title: "Apagado",
            detail: "Hay un aviso. Léelo antes de seguir.",
        },
        Phase::Off => StatusText {
            title: "Apagado",
            detail: "El teclado usa su efecto normal.",
        },
        Phase::Starting => StatusText {
            title: "Encendiendo…",
            detail: "Comprobando el teclado.",
        },
        Phase::On if !status.audio => StatusText {
            title: "Encendido",
            detail: "Conectando con el sonido. Puede tardar.",
        },
        Phase::On => StatusText {
            title: "Encendido",
            detail: match mode {
                Mode::Cover if status.cover => "Siguiendo la música y la portada.",
                Mode::Cover => "Siguiendo la música. No hay portada.",
                Mode::Spectrum => "Siguiendo la música.",
            },
        },
        Phase::Stopping => StatusText {
            title: "Apagando…",
            detail: "No toques el teclado ni la rueda unos 9 s.",
        },
    }
}

pub fn controls_state(status: &Status, mode: Mode) -> Controls {
    Controls {
        power_on: matches!(status.phase, Phase::Starting | Phase::On),
        power_enabled: status.phase != Phase::Stopping,
        background_enabled: mode == Mode::Cover,
    }
}

pub fn mode_label(mode: Mode) -> &'static str {
    match mode {
        Mode::Cover => "Portada",
        Mode::Spectrum => "Espectro",
    }
}

pub fn mode_description(mode: Mode) -> &'static str {
    match mode {
        Mode::Cover => "Los colores principales de lo que suena.",
        Mode::Spectrum => "De azul abajo a rojo arriba.",
    }
}

pub fn background_detail(mode: Mode) -> &'static str {
    match mode {
        Mode::Cover => "Apágalo para ver solo las barras y las teclas.",
        Mode::Spectrum => "Solo se usa con Portada.",
    }
}

pub fn preview_badge_text(live: bool) -> &'static str {
    if live {
        "EN VIVO · TECLADO"
    } else {
        "VISTA PREVIA · MUESTRA"
    }
}

/// Con las luces apagadas y la ventana inactiva, no animamos la muestra.
pub fn should_poll_preview(phase: Phase, window_active: bool) -> bool {
    phase != Phase::Off || window_active
}

/// Calcula el tamaño en píxeles de una tecla normal (1 u) para llenar el escenario con margen.
pub fn keyboard_unit_size(stage_width: f32, stage_height: f32) -> f32 {
    // La carcasa añade 1.06 u de ancho y 1.00 u de alto alrededor de `BOARD`.
    let total_w = BOARD.0 + 1.06;
    let total_h = BOARD.1 + 1.00;
    let avail_w = (stage_width - 36.0).max(260.0);
    let avail_h = (stage_height - 24.0).max(150.0);
    (avail_w / total_w).min(avail_h / total_h).clamp(24.0, 82.0)
}

/// Devuelve `true` si las preferencias cambiaron al aplicar `next`.
pub fn settings_changed(current: Settings, next: Settings) -> bool {
    current != next
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_texts_cover_every_phase_and_mode() {
        let off = Status::default();
        assert_eq!(
            status_text(&off, Mode::Cover),
            StatusText {
                title: "Apagado",
                detail: "El teclado usa su efecto normal.",
            }
        );

        let failed = Status {
            message: Some("motivo".into()),
            ..Status::default()
        };
        assert_eq!(
            status_text(&failed, Mode::Cover).detail,
            "Hay un aviso. Léelo antes de seguir."
        );

        let starting = Status {
            phase: Phase::Starting,
            ..Status::default()
        };
        assert_eq!(
            status_text(&starting, Mode::Cover),
            StatusText {
                title: "Encendiendo…",
                detail: "Comprobando el teclado.",
            }
        );

        let on_no_audio = Status {
            phase: Phase::On,
            audio: false,
            cover: false,
            message: None,
        };
        assert_eq!(
            status_text(&on_no_audio, Mode::Cover),
            StatusText {
                title: "Encendido",
                detail: "Conectando con el sonido. Puede tardar.",
            }
        );

        let on_cover = Status {
            phase: Phase::On,
            audio: true,
            cover: true,
            message: None,
        };
        assert_eq!(
            status_text(&on_cover, Mode::Cover),
            StatusText {
                title: "Encendido",
                detail: "Siguiendo la música y la portada.",
            }
        );

        let on_no_cover = Status {
            phase: Phase::On,
            audio: true,
            cover: false,
            message: None,
        };
        assert_eq!(
            status_text(&on_no_cover, Mode::Cover),
            StatusText {
                title: "Encendido",
                detail: "Siguiendo la música. No hay portada.",
            }
        );
        assert_eq!(
            status_text(&on_no_cover, Mode::Spectrum),
            StatusText {
                title: "Encendido",
                detail: "Siguiendo la música.",
            }
        );

        let stopping = Status {
            phase: Phase::Stopping,
            ..Status::default()
        };
        assert_eq!(
            status_text(&stopping, Mode::Spectrum),
            StatusText {
                title: "Apagando…",
                detail: "No toques el teclado ni la rueda unos 9 s.",
            }
        );
    }

    #[test]
    fn controls_availability_matches_phase_and_mode() {
        let off = Status::default();
        assert_eq!(
            controls_state(&off, Mode::Cover),
            Controls {
                power_on: false,
                power_enabled: true,
                background_enabled: true,
            }
        );

        let starting = Status {
            phase: Phase::Starting,
            ..Status::default()
        };
        assert_eq!(
            controls_state(&starting, Mode::Spectrum),
            Controls {
                power_on: true,
                power_enabled: true,
                background_enabled: false,
            }
        );

        let on = Status {
            phase: Phase::On,
            ..Status::default()
        };
        assert_eq!(
            controls_state(&on, Mode::Cover),
            Controls {
                power_on: true,
                power_enabled: true,
                background_enabled: true,
            }
        );

        let stopping = Status {
            phase: Phase::Stopping,
            ..Status::default()
        };
        assert_eq!(
            controls_state(&stopping, Mode::Cover),
            Controls {
                power_on: false,
                power_enabled: false,
                background_enabled: true,
            }
        );
    }

    #[test]
    fn preview_polling_pauses_only_when_off_and_inactive() {
        assert!(!should_poll_preview(Phase::Off, false));
        assert!(should_poll_preview(Phase::Off, true));
        assert!(should_poll_preview(Phase::On, false));
        assert!(should_poll_preview(Phase::Starting, false));
        assert!(should_poll_preview(Phase::Stopping, false));
    }

    #[test]
    fn preview_badge_distinguishes_live_from_sample() {
        assert_eq!(preview_badge_text(true), "EN VIVO · TECLADO");
        assert_eq!(preview_badge_text(false), "VISTA PREVIA · MUESTRA");
    }

    #[test]
    fn keyboard_unit_size_scales_from_compact_to_large_windows() {
        let compact = keyboard_unit_size(840.0, 340.0);
        assert!((41.0..=48.0).contains(&compact), "got {compact}");
        let large = keyboard_unit_size(1416.0, 660.0);
        assert!((74.0..=82.0).contains(&large), "got {large}");
    }
}
