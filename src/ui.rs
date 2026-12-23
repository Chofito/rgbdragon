//! La interfaz. Muestra el estado del motor y le pasa lo que elige la persona.
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use chofikeyboard::control::{Mode, Phase, Settings, Status};
use chofikeyboard::engine::Engine;
use gpui::{
    App, Context, FocusHandle, FontWeight, KeyBinding, Role, Toggled, Window, actions, div,
    prelude::*, px, rgb,
};

const BG: u32 = 0x101014;
const CARD: u32 = 0x1a1a21;
const CARD_HOVER: u32 = 0x22222c;
const BORDER: u32 = 0x2a2a36;
const TEXT: u32 = 0xf2f2f5;
const MUTED: u32 = 0xa6a6b3;
const ACCENT: u32 = 0x9d7bff;
const ACCENT_BG: u32 = 0x262038;
const SWITCH_OFF: u32 = 0x323240;
const AMBER: u32 = 0xf5b84b;
const AMBER_BG: u32 = 0x241e14;
const AMBER_BORDER: u32 = 0x5c461e;

actions!(chofikeyboard, [Tab, TabPrev]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", Tab, None),
        KeyBinding::new("shift-tab", TabPrev, None),
    ]);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct StatusText {
    title: &'static str,
    detail: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Controls {
    power_on: bool,
    power_enabled: bool,
    background_enabled: bool,
}

/// Los detalles caben en una línea, para que los controles no se muevan.
fn status_text(status: &Status, mode: Mode) -> StatusText {
    match status.phase {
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

fn mode_label(mode: Mode) -> &'static str {
    match mode {
        Mode::Cover => "Portada",
        Mode::Spectrum => "Espectro",
    }
}

fn mode_description(mode: Mode) -> &'static str {
    match mode {
        Mode::Cover => "Los colores principales de lo que suena.",
        Mode::Spectrum => "De azul abajo a rojo arriba.",
    }
}

fn background_detail(mode: Mode) -> &'static str {
    match mode {
        Mode::Cover => "Apágalo para que solo se vean las barras y las teclas.",
        Mode::Spectrum => "Solo se usa con la portada.",
    }
}

fn controls_state(status: &Status, mode: Mode) -> Controls {
    Controls {
        power_on: matches!(status.phase, Phase::Starting | Phase::On),
        power_enabled: status.phase != Phase::Stopping,
        background_enabled: mode == Mode::Cover,
    }
}

fn toggled(on: bool) -> Toggled {
    if on { Toggled::True } else { Toggled::False }
}

fn switch_visual(on: bool, large: bool) -> impl IntoElement {
    let (w, h, knob, pad) = if large {
        (52., 28., 22., 3.)
    } else {
        (44., 24., 18., 3.)
    };
    let offset = if on { w - knob - pad } else { pad };

    div()
        .flex_shrink_0()
        .w(px(w))
        .h(px(h))
        .rounded_full()
        .bg(rgb(if on { ACCENT } else { SWITCH_OFF }))
        .child(
            div()
                .size(px(knob))
                .rounded_full()
                .bg(rgb(TEXT))
                .mt(px(pad))
                .ml(px(offset)),
        )
}

pub struct Panel {
    engine: Rc<RefCell<Engine>>,
    settings: Settings,
    status: Status,
    focus_handle: FocusHandle,
}

impl Panel {
    pub fn new(engine: Rc<RefCell<Engine>>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (settings, status) = {
            let eng = engine.borrow();
            (eng.settings(), eng.status())
        };
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);

        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(200))
                    .await;
                if this.update(cx, |this, cx| this.refresh_status(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();

        Self {
            engine,
            settings,
            status,
            focus_handle,
        }
    }

    fn refresh_status(&mut self, cx: &mut Context<Self>) {
        let next = self.engine.borrow().status();
        if next != self.status {
            self.status = next;
            cx.notify();
        }
    }

    fn toggle_power(&mut self, cx: &mut Context<Self>) {
        match self.status.phase {
            Phase::Off => self.engine.borrow_mut().turn_on(),
            Phase::Starting | Phase::On => self.engine.borrow().turn_off(),
            Phase::Stopping => return,
        }
        self.refresh_status(cx);
    }

    fn apply_settings(&mut self, next: Settings, cx: &mut Context<Self>) {
        if next == self.settings {
            return;
        }
        self.settings = next;
        self.engine.borrow().set_settings(next);
        // `set_settings` puede anotar un aviso si falla el guardado en disco.
        self.status = self.engine.borrow().status();
        cx.notify();
    }

    fn mode_button(
        &self,
        id: &'static str,
        mode: Mode,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let selected = self.settings.mode == mode;
        let label = mode_label(mode);

        div()
            .id(id)
            .flex_1()
            .focusable()
            .tab_stop(true)
            .role(Role::Button)
            .aria_label(label)
            .aria_selected(selected)
            .cursor_pointer()
            .py_2()
            .px_3()
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(if selected { ACCENT } else { BORDER }))
            .bg(rgb(if selected { ACCENT_BG } else { BG }))
            .text_sm()
            .font_weight(if selected {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::NORMAL
            })
            .text_color(rgb(if selected { TEXT } else { MUTED }))
            .flex()
            .items_center()
            .justify_center()
            .hover(|s| s.border_color(rgb(ACCENT)))
            .focus_visible(|s| s.border_color(rgb(TEXT)))
            .child(label)
            .on_click(cx.listener(move |this, _, _, cx| {
                let mut next = this.settings;
                next.mode = mode;
                this.apply_settings(next, cx);
            }))
    }
}

impl Render for Panel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let info = status_text(&self.status, self.settings.mode);
        let controls = controls_state(&self.status, self.settings.mode);
        let bg_detail = background_detail(self.settings.mode);

        let header = div()
            .w_full()
            .flex()
            .items_start()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT))
                            .child("chofikeyboard"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(MUTED))
                            .child("Luces para el K673 PRO"),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .px_2()
                    .py_1()
                    .rounded(px(8.))
                    .bg(rgb(AMBER_BG))
                    .border_1()
                    .border_color(rgb(AMBER_BORDER))
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(AMBER))
                    .child("Experimental"),
            );

        let power_card = div()
            .w_full()
            .p_4()
            .rounded(px(12.))
            .bg(rgb(CARD))
            .border_1()
            .border_color(rgb(BORDER))
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT))
                            .child(info.title),
                    )
                    .child(div().text_xs().text_color(rgb(MUTED)).child(info.detail)),
            )
            .child(
                div()
                    .id("power-switch")
                    .flex_shrink_0()
                    .role(Role::Switch)
                    .aria_label("Encender o apagar las luces")
                    .aria_toggled(toggled(controls.power_on))
                    .rounded_full()
                    .p(px(2.))
                    .border_1()
                    .border_color(rgb(CARD))
                    .when(controls.power_enabled, |el| {
                        el.focusable()
                            .tab_stop(true)
                            .cursor_pointer()
                            .hover(|s| s.border_color(rgb(BORDER)))
                            .focus_visible(|s| s.border_color(rgb(ACCENT)))
                    })
                    .when(!controls.power_enabled, |el| el.opacity(0.45))
                    .child(switch_visual(controls.power_on, true))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_power(cx))),
            );

        let message_card = self.status.message.as_ref().map(|message| {
            div()
                .w_full()
                .px_3()
                .py_2()
                .rounded(px(10.))
                .bg(rgb(AMBER_BG))
                .border_1()
                .border_color(rgb(AMBER_BORDER))
                .text_xs()
                .text_color(rgb(TEXT))
                .child(message.clone())
        });

        let colors_card = div()
            .w_full()
            .p_3()
            .rounded(px(12.))
            .bg(rgb(CARD))
            .border_1()
            .border_color(rgb(BORDER))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(TEXT))
                    .child("Colores"),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .gap_2()
                    .child(self.mode_button("mode-cover", Mode::Cover, cx))
                    .child(self.mode_button("mode-spectrum", Mode::Spectrum, cx)),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(MUTED))
                    .child(mode_description(self.settings.mode)),
            );

        let keys_row = div()
            .id("row-keys")
            .w_full()
            .focusable()
            .tab_stop(true)
            .role(Role::Switch)
            .aria_label("Luces al pulsar teclas")
            .aria_toggled(toggled(self.settings.keys))
            .cursor_pointer()
            .p_3()
            .rounded(px(10.))
            .bg(rgb(CARD))
            .border_1()
            .border_color(rgb(BORDER))
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .hover(|s| s.bg(rgb(CARD_HOVER)))
            .focus_visible(|s| s.border_color(rgb(ACCENT)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT))
                            .child("Luces al pulsar teclas"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(MUTED))
                            .child("Cada tecla se enciende y se apaga en 2 segundos."),
                    ),
            )
            .child(switch_visual(self.settings.keys, false))
            .on_click(cx.listener(|this, _, _, cx| {
                let mut next = this.settings;
                next.keys = !next.keys;
                this.apply_settings(next, cx);
            }));

        let background_row = div()
            .id("row-background")
            .w_full()
            .role(Role::Switch)
            .aria_label("Fondo tenue")
            .aria_toggled(toggled(self.settings.background))
            .p_3()
            .rounded(px(10.))
            .bg(rgb(CARD))
            .border_1()
            .border_color(rgb(BORDER))
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .when(controls.background_enabled, |el| {
                el.focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(CARD_HOVER)))
                    .focus_visible(|s| s.border_color(rgb(ACCENT)))
            })
            .when(!controls.background_enabled, |el| el.opacity(0.5))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT))
                            .child("Fondo tenue"),
                    )
                    .child(div().text_xs().text_color(rgb(MUTED)).child(bg_detail)),
            )
            .child(switch_visual(self.settings.background, false))
            .on_click(cx.listener(|this, _, _, cx| {
                if !controls_state(&this.status, this.settings.mode).background_enabled {
                    return;
                }
                let mut next = this.settings;
                next.background = !next.background;
                this.apply_settings(next, cx);
            }));

        let footer = div()
            .w_full()
            .pt_1()
            .text_xs()
            .text_color(rgb(MUTED))
            .child("Al apagar, una tecla pulsada puede repetirse cerca de un segundo. Suelta antes el teclado y la rueda.");

        div()
            .id("root")
            .role(Role::Application)
            .aria_label("chofikeyboard")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|_, _: &Tab, window, cx| window.focus_next(cx)))
            .on_action(cx.listener(|_, _: &TabPrev, window, cx| window.focus_prev(cx)))
            .size_full()
            .overflow_y_scroll()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .font_family("Segoe UI")
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p_4()
                    .child(header)
                    .child(power_card)
                    .children(message_card)
                    .child(colors_card)
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(keys_row)
                            .child(background_row),
                    )
                    .child(footer),
            )
    }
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
    fn mode_texts_and_background_detail_match_selection() {
        assert_eq!(mode_label(Mode::Cover), "Portada");
        assert_eq!(
            mode_description(Mode::Cover),
            "Los colores principales de lo que suena."
        );
        assert_eq!(
            background_detail(Mode::Cover),
            "Apágalo para que solo se vean las barras y las teclas."
        );

        assert_eq!(mode_label(Mode::Spectrum), "Espectro");
        assert_eq!(
            mode_description(Mode::Spectrum),
            "De azul abajo a rojo arriba."
        );
        assert_eq!(
            background_detail(Mode::Spectrum),
            "Solo se usa con la portada."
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
}
