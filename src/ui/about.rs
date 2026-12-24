//! Sección «Acerca de» con información real del proyecto, créditos y garantías.

use gpui::{FontWeight, IntoElement, div, prelude::*, px, rgb};

use super::theme::{
    ACCENT_NEUTRAL, BG_BAR, BG_CONTROL, BORDER, BORDER_STRONG, BORDER_SUBTLE, FONT_DISPLAY,
    FONT_UI, TEXT, TEXT_DIM, TEXT_MUTED,
};

fn info_row(label: &'static str, value: &'static str) -> impl IntoElement {
    div()
        .w_full()
        .py_2()
        .border_b_1()
        .border_color(rgb(BORDER_SUBTLE))
        .flex()
        .items_center()
        .justify_between()
        .gap_4()
        .child(
            div()
                .text_xs()
                .font_family(FONT_DISPLAY)
                .text_color(rgb(TEXT_DIM))
                .child(label),
        )
        .child(
            div()
                .text_sm()
                .font_family(FONT_UI)
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(TEXT))
                .child(value),
        )
}

fn note_block(title: &'static str, body: &'static str) -> impl IntoElement {
    div()
        .flex_1()
        .min_w_0()
        .py_3()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .font_family(FONT_DISPLAY)
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(ACCENT_NEUTRAL))
                .child(title),
        )
        .child(
            div()
                .font_family(FONT_UI)
                .text_sm()
                .line_height(px(20.))
                .text_color(rgb(TEXT_MUTED))
                .child(body),
        )
}

pub fn render_about() -> impl IntoElement {
    let version = concat!("Versión ", env!("CARGO_PKG_VERSION"));

    div()
        .id("about")
        .size_full()
        .overflow_y_scroll()
        .px_6()
        .py_6()
        .flex()
        .flex_col()
        .gap_5()
        .child(
            // Cabecera de identidad del proyecto.
            div()
                .w_full()
                .pb_4()
                .border_b_1()
                .border_color(rgb(BORDER))
                .flex()
                .items_center()
                .justify_between()
                .gap_4()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .font_family(FONT_DISPLAY)
                                .text_size(px(24.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(TEXT))
                                .child("chofikeyboard"),
                        )
                        .child(
                            div()
                                .font_family(FONT_UI)
                                .text_sm()
                                .text_color(rgb(TEXT_MUTED))
                                .child("Luces reactivas a la música para el Redragon K673 PRO."),
                        ),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .px_3()
                        .py_1()
                        .rounded(px(6.))
                        .bg(rgb(BG_CONTROL))
                        .border_1()
                        .border_color(rgb(BORDER_STRONG))
                        .font_family(FONT_DISPLAY)
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(TEXT))
                        .child(version),
                ),
        )
        .child(
            // Ficha técnica en dos columnas sin aspecto de tarjetas apiladas.
            div()
                .w_full()
                .flex()
                .gap_6()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(info_row("AUTOR", "Rodolfo Robles"))
                        .child(info_row("LICENCIA", "MIT"))
                        .child(info_row("INTERFAZ", "Hecho con GPUI")),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(info_row("TECLADO", "Redragon K673 PRO"))
                        .child(info_row("CONEXIÓN", "Cable USB"))
                        .child(info_row("SISTEMA", "Windows 11")),
                ),
        )
        .child(
            // Garantías de hardware y privacidad.
            div()
                .w_full()
                .px_4()
                .py_1()
                .bg(rgb(BG_BAR))
                .border_1()
                .border_color(rgb(BORDER))
                .rounded(px(6.))
                .flex()
                .gap_6()
                .child(note_block(
                    "TECLADO Y FIRMWARE",
                    "No escribe la configuración guardada en el teclado ni toca el firmware. Al apagar, el teclado vuelve a su efecto normal.",
                ))
                .child(note_block(
                    "PRIVACIDAD EN TIEMPO REAL",
                    "El sonido, la portada y las teclas se usan al momento y no se guardan ni se envían.",
                )),
        )
        .child(
            // Créditos y compatibilidad.
            div()
                .w_full()
                .pt_2()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .font_family(FONT_DISPLAY)
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(TEXT_DIM))
                        .child("CRÉDITOS Y COMPATIBILIDAD"),
                )
                .child(
                    div()
                        .font_family(FONT_UI)
                        .text_sm()
                        .line_height(px(20.))
                        .text_color(rgb(TEXT_MUTED))
                        .child("El mapa de teclas y parte del protocolo proceden de K673 Control, de A7ALABS (MIT). Funciona por cable USB en Windows 11. La versión de macOS todavía no está lista."),
                ),
        )
}
