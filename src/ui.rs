//! Interfaz principal de chofikeyboard: escenario del teclado, consola de efectos y navegación.

mod about;
mod keyboard;
mod state;
mod theme;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use chofikeyboard::control::{Mode, Phase, Settings, Status};
use chofikeyboard::engine::Engine;
use gpui::{
    App, Context, FocusHandle, FontWeight, KeyBinding, Role, Toggled, Window, actions, div,
    linear_color_stop, linear_gradient, prelude::*, px, rgb,
};

use state::{
    Section, background_detail, controls_state, keyboard_unit_size, mode_description, mode_label,
    preview_badge_text, settings_changed, should_poll_preview, status_text,
};
use theme::{
    ACCENT_INK, ACCENT_NEUTRAL, AMBER, AMBER_BG, AMBER_BORDER, BG_APP, BG_BAR, BG_CONTROL,
    BG_CONTROL_HOVER, BG_RAIL, BG_SELECTED, BG_STAGE_BOTTOM, BG_STAGE_TOP, BORDER, BORDER_STRONG,
    BORDER_SUBTLE, FONT_DISPLAY, FONT_UI, LIVE_BG, LIVE_BORDER, LIVE_DOT, SWITCH_OFF, TEXT,
    TEXT_DIM, TEXT_MUTED,
};

const RAIL_WIDTH: f32 = 180.0;
const HEADER_HEIGHT: f32 = 58.0;
const STAGE_BAR_HEIGHT: f32 = 36.0;
const CONSOLE_EST_HEIGHT: f32 = 148.0;
const FOOTER_HEIGHT: f32 = 34.0;

actions!(chofikeyboard, [Tab, TabPrev]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", Tab, None),
        KeyBinding::new("shift-tab", TabPrev, None),
    ]);
}

fn toggled(on: bool) -> Toggled {
    if on { Toggled::True } else { Toggled::False }
}

fn switch_visual(on: bool) -> impl IntoElement {
    let (w, h, knob, pad) = (40., 22., 16., 3.);
    let offset = if on { w - knob - pad } else { pad };
    let track = if on { ACCENT_NEUTRAL } else { SWITCH_OFF };
    let thumb = if on { ACCENT_INK } else { TEXT };

    div()
        .flex_shrink_0()
        .w(px(w))
        .h(px(h))
        .rounded_full()
        .bg(rgb(track))
        .child(
            div()
                .size(px(knob))
                .rounded_full()
                .bg(rgb(thumb))
                .mt(px(pad))
                .ml(px(offset)),
        )
}

fn telemetry_pill(label: &'static str, active: bool) -> impl IntoElement {
    let dot_color = if active { LIVE_DOT } else { BORDER_STRONG };
    let text_color = if active { TEXT } else { TEXT_DIM };

    div()
        .flex_shrink_0()
        .px_2()
        .py_1()
        .rounded(px(4.))
        .bg(rgb(BG_CONTROL))
        .border_1()
        .border_color(rgb(if active { LIVE_BORDER } else { BORDER_SUBTLE }))
        .flex()
        .items_center()
        .gap_1()
        .child(div().size(px(6.)).rounded_full().bg(rgb(dot_color)))
        .child(
            div()
                .font_family(FONT_DISPLAY)
                .text_size(px(11.))
                .text_color(rgb(text_color))
                .whitespace_nowrap()
                .child(label),
        )
}

fn mode_swatch(mode: Mode) -> impl IntoElement {
    match mode {
        Mode::Cover => div()
            .w_full()
            .h(px(3.))
            .rounded_full()
            .overflow_hidden()
            .flex()
            .child(div().flex_1().h_full().bg(rgb(0xe06d53)))
            .child(div().flex_1().h_full().bg(rgb(0xf0b44c)))
            .child(div().flex_1().h_full().bg(rgb(0x7c8cf8))),
        Mode::Spectrum => div()
            .w_full()
            .h(px(3.))
            .rounded_full()
            .overflow_hidden()
            .flex()
            .child(div().flex_1().h_full().bg(rgb(0x3b82f6)))
            .child(div().flex_1().h_full().bg(rgb(0x22d3ee)))
            .child(div().flex_1().h_full().bg(rgb(0x34d399)))
            .child(div().flex_1().h_full().bg(rgb(0xf59e0b)))
            .child(div().flex_1().h_full().bg(rgb(0xef4444))),
    }
}

pub struct Panel {
    engine: Rc<RefCell<Engine>>,
    settings: Settings,
    status: Status,
    lights: [[u8; 3]; 96],
    live: bool,
    section: Section,
    focus_handle: FocusHandle,
}

impl Panel {
    pub fn new(engine: Rc<RefCell<Engine>>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (settings, status, preview) = {
            let mut eng = engine.borrow_mut();
            (eng.settings(), eng.status(), eng.preview())
        };
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);

        let window_handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                let active = cx
                    .update_window(window_handle, |_, window, _| window.is_window_active())
                    .unwrap_or(false);
                if this.update(cx, |this, cx| this.tick(active, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();

        Self {
            engine,
            settings,
            status,
            lights: preview.lights,
            live: preview.live,
            section: Section::Lighting,
            focus_handle,
        }
    }

    fn tick(&mut self, window_active: bool, cx: &mut Context<Self>) {
        let next_status = self.engine.borrow().status();
        let mut changed = false;

        if next_status != self.status {
            self.status = next_status;
            changed = true;
        }

        if should_poll_preview(self.status.phase, window_active) {
            let next_preview = self.engine.borrow_mut().preview();
            if next_preview.lights != self.lights || next_preview.live != self.live {
                self.lights = next_preview.lights;
                self.live = next_preview.live;
                changed = true;
            }
        }

        if changed {
            cx.notify();
        }
    }

    fn toggle_power(&mut self, cx: &mut Context<Self>) {
        match self.status.phase {
            Phase::Off => self.engine.borrow_mut().turn_on(),
            Phase::Starting | Phase::On => self.engine.borrow().turn_off(),
            Phase::Stopping => return,
        }
        let next_status = self.engine.borrow().status();
        if next_status != self.status {
            self.status = next_status;
            cx.notify();
        }
    }

    fn apply_settings(&mut self, next: Settings, cx: &mut Context<Self>) {
        if !settings_changed(self.settings, next) {
            return;
        }
        self.settings = next;
        self.engine.borrow().set_settings(next);
        // `set_settings` puede anotar un aviso si falla el guardado en disco.
        self.status = self.engine.borrow().status();
        let preview = self.engine.borrow_mut().preview();
        self.lights = preview.lights;
        self.live = preview.live;
        cx.notify();
    }

    fn nav_button(
        &self,
        id: &'static str,
        section: Section,
        label: &'static str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let selected = self.section == section;

        div()
            .id(id)
            .w_full()
            .focusable()
            .tab_stop(true)
            .role(Role::Button)
            .aria_label(label)
            .aria_selected(selected)
            .cursor_pointer()
            .px_3()
            .py_2()
            .rounded(px(6.))
            .border_1()
            .border_color(rgb(if selected { BORDER_STRONG } else { BG_RAIL }))
            .bg(rgb(if selected { BG_SELECTED } else { BG_RAIL }))
            .flex()
            .items_center()
            .gap_2()
            .hover(|s| s.bg(rgb(if selected { BG_SELECTED } else { BG_CONTROL })))
            .focus_visible(|s| s.border_color(rgb(TEXT)))
            .child(
                div()
                    .w(px(3.))
                    .h(px(14.))
                    .rounded_full()
                    .bg(rgb(if selected { ACCENT_NEUTRAL } else { BG_RAIL })),
            )
            .child(
                div()
                    .font_family(FONT_DISPLAY)
                    .text_sm()
                    .font_weight(if selected {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(rgb(if selected { TEXT } else { TEXT_MUTED }))
                    .child(label),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.section != section {
                    this.section = section;
                    cx.notify();
                }
            }))
    }

    fn mode_tile(&self, id: &'static str, mode: Mode, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = self.settings.mode == mode;
        let label = mode_label(mode);

        div()
            .id(id)
            .flex_1()
            .min_w_0()
            .focusable()
            .tab_stop(true)
            .role(Role::Button)
            .aria_label(label)
            .aria_selected(selected)
            .cursor_pointer()
            .px_3()
            .py_2()
            .rounded(px(6.))
            .border_1()
            .border_color(rgb(if selected { ACCENT_NEUTRAL } else { BORDER }))
            .bg(rgb(if selected { BG_SELECTED } else { BG_CONTROL }))
            .flex()
            .flex_col()
            .gap_2()
            .hover(|s| {
                s.border_color(rgb(if selected {
                    ACCENT_NEUTRAL
                } else {
                    BORDER_STRONG
                }))
                .bg(rgb(if selected {
                    BG_SELECTED
                } else {
                    BG_CONTROL_HOVER
                }))
            })
            .focus_visible(|s| s.border_color(rgb(TEXT)))
            .child(mode_swatch(mode))
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .font_family(FONT_DISPLAY)
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT))
                            .child(label),
                    )
                    .child(div().size(px(7.)).rounded_full().bg(rgb(if selected {
                        ACCENT_NEUTRAL
                    } else {
                        BORDER_STRONG
                    }))),
            )
            .child(
                div()
                    .font_family(FONT_UI)
                    .text_xs()
                    .line_height(px(15.))
                    .text_color(rgb(TEXT_MUTED))
                    .child(mode_description(mode)),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                let mut next = this.settings;
                next.mode = mode;
                this.apply_settings(next, cx);
            }))
    }

    fn render_rail(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(RAIL_WIDTH))
            .h_full()
            .flex_shrink_0()
            .bg(rgb(BG_RAIL))
            .border_r_1()
            .border_color(rgb(BORDER))
            .flex()
            .flex_col()
            .justify_between()
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .child(
                        // Marca de la app y modelo de teclado.
                        div()
                            .w_full()
                            .h(px(HEADER_HEIGHT))
                            .px_4()
                            .border_b_1()
                            .border_color(rgb(BORDER))
                            .flex()
                            .flex_col()
                            .justify_center()
                            .child(
                                div()
                                    .font_family(FONT_DISPLAY)
                                    .text_base()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(TEXT))
                                    .whitespace_nowrap()
                                    .child("chofikeyboard"),
                            )
                            .child(
                                div()
                                    .font_family(FONT_DISPLAY)
                                    .text_size(px(11.))
                                    .text_color(rgb(TEXT_DIM))
                                    .whitespace_nowrap()
                                    .child("K673 PRO · USB"),
                            ),
                    )
                    .child(
                        // Navegación principal (lista preparada para crecer).
                        div()
                            .w_full()
                            .p_3()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .px_2()
                                    .pb_1()
                                    .font_family(FONT_DISPLAY)
                                    .text_size(px(10.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(TEXT_DIM))
                                    .child("SECCIONES"),
                            )
                            .child(self.nav_button(
                                "nav-lighting",
                                Section::Lighting,
                                "Iluminación",
                                cx,
                            ))
                            .child(self.nav_button("nav-about", Section::About, "Acerca de", cx)),
                    ),
            )
            .child(
                // Pie discreto del riel con versión.
                div()
                    .w_full()
                    .h(px(FOOTER_HEIGHT))
                    .px_4()
                    .border_t_1()
                    .border_color(rgb(BORDER))
                    .flex()
                    .items_center()
                    .font_family(FONT_DISPLAY)
                    .text_size(px(11.))
                    .text_color(rgb(TEXT_DIM))
                    .child(concat!("v", env!("CARGO_PKG_VERSION"))),
            )
    }

    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let info = status_text(&self.status, self.settings.mode);
        let controls = controls_state(&self.status, self.settings.mode);

        let phase_dot = match self.status.phase {
            Phase::On => LIVE_DOT,
            Phase::Starting | Phase::Stopping => AMBER,
            Phase::Off => BORDER_STRONG,
        };

        div()
            .w_full()
            .h(px(HEADER_HEIGHT))
            .flex_shrink_0()
            .px_5()
            .bg(rgb(BG_BAR))
            .border_b_1()
            .border_color(rgb(BORDER))
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .child(
                // Estado en dos líneas fijas: nunca empuja los controles de la derecha.
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().size(px(8.)).rounded_full().bg(rgb(phase_dot)))
                            .child(
                                div()
                                    .font_family(FONT_DISPLAY)
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(TEXT))
                                    .whitespace_nowrap()
                                    .child(info.title),
                            ),
                    )
                    .child(
                        div()
                            .font_family(FONT_UI)
                            .text_xs()
                            .text_color(rgb(TEXT_MUTED))
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .child(info.detail),
                    ),
            )
            .child(
                // Telemetría fija, interruptor principal y etiqueta Experimental en la esquina.
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(telemetry_pill("Sonido", self.status.audio))
                    .child(telemetry_pill("Portada", self.status.cover))
                    .child(div().w(px(1.)).h(px(22.)).bg(rgb(BORDER)))
                    .child(
                        div()
                            .id("power-switch")
                            .flex_shrink_0()
                            .role(Role::Switch)
                            .aria_label("Encender o apagar las luces")
                            .aria_toggled(toggled(controls.power_on))
                            .px_2()
                            .py_1()
                            .rounded(px(6.))
                            .border_1()
                            .border_color(rgb(BG_BAR))
                            .flex()
                            .items_center()
                            .gap_2()
                            .when(controls.power_enabled, |el| {
                                el.focusable()
                                    .tab_stop(true)
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgb(BG_CONTROL)).border_color(rgb(BORDER)))
                                    .focus_visible(|s| s.border_color(rgb(TEXT)))
                            })
                            .when(!controls.power_enabled, |el| el.opacity(0.45))
                            .child(
                                div()
                                    .font_family(FONT_DISPLAY)
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(TEXT))
                                    .whitespace_nowrap()
                                    .child("Luces"),
                            )
                            .child(switch_visual(controls.power_on))
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_power(cx))),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .px_2()
                            .py_1()
                            .rounded(px(4.))
                            .bg(rgb(AMBER_BG))
                            .border_1()
                            .border_color(rgb(AMBER_BORDER))
                            .font_family(FONT_DISPLAY)
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(AMBER))
                            .whitespace_nowrap()
                            .child("Experimental"),
                    ),
            )
    }

    fn render_stage(&self, window: &Window) -> impl IntoElement {
        let viewport = window.viewport_size();
        let stage_w = (f32::from(viewport.width) - RAIL_WIDTH).max(320.0);
        let stage_h = (f32::from(viewport.height)
            - HEADER_HEIGHT
            - STAGE_BAR_HEIGHT
            - CONSOLE_EST_HEIGHT
            - FOOTER_HEIGHT)
            .max(180.0);
        let unit = keyboard_unit_size(stage_w, stage_h);

        let badge = div()
            .flex_shrink_0()
            .px_2()
            .py_1()
            .rounded(px(4.))
            .bg(rgb(if self.live { LIVE_BG } else { BG_CONTROL }))
            .border_1()
            .border_color(rgb(if self.live { LIVE_BORDER } else { BORDER }))
            .flex()
            .items_center()
            .gap_2()
            .child(div().size(px(7.)).rounded_full().bg(rgb(if self.live {
                LIVE_DOT
            } else {
                TEXT_DIM
            })))
            .child(
                div()
                    .font_family(FONT_DISPLAY)
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(if self.live { TEXT } else { TEXT_MUTED }))
                    .whitespace_nowrap()
                    .child(preview_badge_text(self.live)),
            );

        let model_tag = div()
            .flex_shrink_0()
            .font_family(FONT_DISPLAY)
            .text_size(px(11.))
            .text_color(rgb(TEXT_DIM))
            .whitespace_nowrap()
            .child("Para el Redragon K673 PRO · US");

        // Franja superior propia en flujo normal: nunca se superpone a la carcasa.
        let stage_bar = div()
            .w_full()
            .h(px(STAGE_BAR_HEIGHT))
            .flex_shrink_0()
            .px_4()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .child(badge)
            .child(model_tag);

        let error_overlay = self.status.message.as_ref().map(|message| {
            div()
                .absolute()
                .left_4()
                .right_4()
                .bottom_3()
                .px_3()
                .py_2()
                .rounded(px(6.))
                .bg(rgb(AMBER_BG))
                .border_1()
                .border_color(rgb(AMBER_BORDER))
                .font_family(FONT_UI)
                .text_xs()
                .line_height(px(17.))
                .text_color(rgb(TEXT))
                .child(message.clone())
        });

        div()
            .relative()
            .flex_1()
            .min_h(px(180.))
            .w_full()
            .bg(linear_gradient(
                180.,
                linear_color_stop(rgb(BG_STAGE_TOP), 0.),
                linear_color_stop(rgb(BG_STAGE_BOTTOM), 1.),
            ))
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(stage_bar)
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .px_4()
                    .pb_3()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(keyboard::render_keyboard(&self.lights, unit)),
            )
            .children(error_overlay)
    }

    fn render_console(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let controls = controls_state(&self.status, self.settings.mode);
        let bg_detail = background_detail(self.settings.mode);

        let keys_toggle = div()
            .id("row-keys")
            .w_full()
            .focusable()
            .tab_stop(true)
            .role(Role::Switch)
            .aria_label("Luz al pulsar teclas")
            .aria_toggled(toggled(self.settings.keys))
            .cursor_pointer()
            .px_3()
            .py(px(6.))
            .rounded(px(6.))
            .border_1()
            .border_color(rgb(BORDER_SUBTLE))
            .bg(rgb(BG_BAR))
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .hover(|s| s.bg(rgb(BG_CONTROL)).border_color(rgb(BORDER)))
            .focus_visible(|s| s.border_color(rgb(TEXT)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .font_family(FONT_DISPLAY)
                            .text_size(px(13.))
                            .line_height(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT))
                            .child("Luz al pulsar teclas"),
                    )
                    .child(
                        div()
                            .font_family(FONT_UI)
                            .text_size(px(11.5))
                            .line_height(px(15.))
                            .text_color(rgb(TEXT_MUTED))
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .child("Cada tecla se enciende y se apaga en 2 s."),
                    ),
            )
            .child(switch_visual(self.settings.keys))
            .on_click(cx.listener(|this, _, _, cx| {
                let mut next = this.settings;
                next.keys = !next.keys;
                this.apply_settings(next, cx);
            }));

        let background_toggle = div()
            .id("row-background")
            .w_full()
            .role(Role::Switch)
            .aria_label("Fondo tenue")
            .aria_toggled(toggled(self.settings.background))
            .px_3()
            .py(px(6.))
            .rounded(px(6.))
            .border_1()
            .border_color(rgb(BORDER_SUBTLE))
            .bg(rgb(BG_BAR))
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .when(controls.background_enabled, |el| {
                el.focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(BG_CONTROL)).border_color(rgb(BORDER)))
                    .focus_visible(|s| s.border_color(rgb(TEXT)))
            })
            .when(!controls.background_enabled, |el| el.opacity(0.45))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .font_family(FONT_DISPLAY)
                            .text_size(px(13.))
                            .line_height(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT))
                            .child("Fondo tenue"),
                    )
                    .child(
                        div()
                            .font_family(FONT_UI)
                            .text_size(px(11.5))
                            .line_height(px(15.))
                            .text_color(rgb(TEXT_MUTED))
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .child(bg_detail),
                    ),
            )
            .child(switch_visual(self.settings.background))
            .on_click(cx.listener(|this, _, _, cx| {
                if !controls_state(&this.status, this.settings.mode).background_enabled {
                    return;
                }
                let mut next = this.settings;
                next.background = !next.background;
                this.apply_settings(next, cx);
            }));

        // Altura natural sin recortar ninguna fila en ningún tamaño de ventana.
        div()
            .w_full()
            .flex_shrink_0()
            .px_5()
            .py_3()
            .bg(rgb(BG_BAR))
            .border_t_1()
            .border_color(rgb(BORDER))
            .flex()
            .gap_5()
            .child(
                // Columna de efectos (diseñada para añadir más presets sin romper el esquema).
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .font_family(FONT_DISPLAY)
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT_DIM))
                            .child("EFECTO DE ILUMINACIÓN"),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .gap_3()
                            .child(self.mode_tile("mode-cover", Mode::Cover, cx))
                            .child(self.mode_tile("mode-spectrum", Mode::Spectrum, cx)),
                    ),
            )
            .child(div().w(px(1.)).bg(rgb(BORDER_SUBTLE)))
            .child(
                // Columna de ajustes del efecto.
                div()
                    .w(px(344.))
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .font_family(FONT_DISPLAY)
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT_DIM))
                            .child("AJUSTES"),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(keys_toggle)
                            .child(background_toggle),
                    ),
            )
    }

    fn render_footer(&self) -> impl IntoElement {
        div()
            .w_full()
            .h(px(FOOTER_HEIGHT))
            .flex_shrink_0()
            .px_5()
            .bg(rgb(BG_APP))
            .border_t_1()
            .border_color(rgb(BORDER))
            .flex()
            .items_center()
            .gap_2()
            .child(div().size(px(6.)).rounded_full().bg(rgb(AMBER)))
            .child(
                div()
                    .font_family(FONT_UI)
                    .text_xs()
                    .text_color(rgb(TEXT_MUTED))
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .child("Al apagar, una tecla pulsada puede repetirse cerca de un segundo. Suelta antes el teclado y la rueda."),
            )
    }
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.section {
            Section::Lighting => div()
                .flex_1()
                .min_h(px(0.))
                .w_full()
                .flex()
                .flex_col()
                .child(self.render_stage(window))
                .child(self.render_console(cx)),
            Section::About => {
                let error_bar = self.status.message.as_ref().map(|message| {
                    div()
                        .w_full()
                        .px_5()
                        .py_2()
                        .bg(rgb(AMBER_BG))
                        .border_b_1()
                        .border_color(rgb(AMBER_BORDER))
                        .font_family(FONT_UI)
                        .text_xs()
                        .text_color(rgb(TEXT))
                        .child(message.clone())
                });
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .flex()
                    .flex_col()
                    .bg(rgb(BG_APP))
                    .children(error_bar)
                    .child(about::render_about())
            }
        };

        div()
            .id("root")
            .role(Role::Application)
            .aria_label("chofikeyboard")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|_, _: &Tab, window, cx| window.focus_next(cx)))
            .on_action(cx.listener(|_, _: &TabPrev, window, cx| window.focus_prev(cx)))
            .size_full()
            .bg(rgb(BG_APP))
            .text_color(rgb(TEXT))
            .font_family(FONT_UI)
            .flex()
            .child(self.render_rail(cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(self.render_header(cx))
                    .child(body)
                    .child(self.render_footer()),
            )
    }
}
