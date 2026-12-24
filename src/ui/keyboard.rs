//! Dibujo en código del Redragon K673 PRO (distribución US según `keys::CAPS`).
//! Dos pasadas: primero toda la luz difusa bajo la placa, después las teclas en relieve.

use chofikeyboard::keys::{BOARD, CAPS, Cap, KNOB};
use gpui::{
    BoxShadow, FontWeight, IntoElement, div, linear_color_stop, linear_gradient, point, prelude::*,
    px, rgb, rgba,
};

use super::theme::{
    CHASSIS_BOTTOM, CHASSIS_INNER, CHASSIS_RIM, CHASSIS_TOP, FONT_DISPLAY, FONT_SYMBOL, KEY_SKIRT,
    KEY_TOP_END, KEY_TOP_START, KeyVisual, PLATE_BG, PLATE_BORDER, key_visual,
};

/// Renderiza el teclado completo con carcasa, luz continua bajo las teclas, relieve, pilotos y rueda.
pub fn render_keyboard(lights: &[[u8; 3]; 96], unit: f32) -> impl IntoElement {
    let bezel_x = unit * 0.53;
    let bezel_y = unit * 0.50;
    let well_pad_x = unit * 0.14;
    let well_pad_y = unit * 0.14;

    let board_w = BOARD.0 * unit;
    let board_h = BOARD.1 * unit;
    let well_w = board_w + well_pad_x * 2.0;
    let well_h = board_h + well_pad_y * 2.0;
    let chassis_w = board_w + bezel_x * 2.0;
    let chassis_h = board_h + bezel_y * 2.0;

    let inner_inset = unit * 0.15;
    let inner_w = chassis_w - inner_inset * 2.0;
    let inner_h = chassis_h - inner_inset * 2.0;

    let well_left = (inner_w - well_w) * 0.5;
    let well_top = (inner_h - well_h) * 0.5;

    let knob_visual = key_visual(lights[KNOB.slot]);

    // Pasada 1: toda la luz bajo la placa, sin `BoxShadow`, para que se mezcle entre teclas.
    let mut plate = div().relative().w(px(board_w)).h(px(board_h));
    for cap in &CAPS {
        let vis = key_visual(lights[cap.slot]);
        if vis.halo_rgba.is_some() || vis.core_rgba.is_some() {
            plate = plate.child(render_cap_light(cap, vis, unit));
        }
    }
    if knob_visual.halo_rgba.is_some() || knob_visual.core_rgba.is_some() {
        plate = plate.child(render_knob_light(knob_visual, unit));
    }

    // Pasada 2: todas las teclas, la rueda y los tres pilotos por encima de la luz.
    for cap in &CAPS {
        let vis = key_visual(lights[cap.slot]);
        plate = plate.child(render_cap(cap, vis, unit));
    }
    plate = plate
        .child(render_knob(knob_visual, unit))
        .child(render_indicators(unit));

    // Carcasa exterior gris carbón con bisel claro y sombra negra sobre el fondo.
    div()
        .relative()
        .w(px(chassis_w))
        .h(px(chassis_h))
        .rounded(px(unit * 0.42))
        .bg(linear_gradient(
            180.,
            linear_color_stop(rgb(CHASSIS_TOP), 0.),
            linear_color_stop(rgb(CHASSIS_BOTTOM), 1.),
        ))
        .border_1()
        .border_color(rgb(CHASSIS_RIM))
        .shadow(vec![BoxShadow {
            color: rgba(0x000000b8).into(),
            offset: point(px(0.), px(unit * 0.24)),
            blur_radius: px(unit * 0.62),
            spread_radius: px(unit * 0.02),
            inset: false,
        }])
        .child(
            // Marco interior más oscuro que rodea la placa.
            div()
                .absolute()
                .left(px(inner_inset))
                .top(px(inner_inset))
                .w(px(inner_w))
                .h(px(inner_h))
                .rounded(px(unit * 0.28))
                .bg(rgb(CHASSIS_INNER))
                .border_1()
                .border_color(rgb(0x23262d))
                .child(
                    // Placa profunda donde se acumula la luz bajo las teclas.
                    div()
                        .absolute()
                        .left(px(well_left))
                        .top(px(well_top))
                        .w(px(well_w))
                        .h(px(well_h))
                        .rounded(px(unit * 0.16))
                        .bg(rgb(PLATE_BG))
                        .border_1()
                        .border_color(rgb(PLATE_BORDER))
                        .overflow_hidden()
                        .child(
                            div()
                                .absolute()
                                .left(px(well_pad_x))
                                .top(px(well_pad_y))
                                .child(plate),
                        ),
                ),
        )
}

/// Pinta dos rectángulos redondeados translúcidos bajo una tecla para llenar los huecos.
fn render_cap_light(cap: &Cap, visual: KeyVisual, unit: f32) -> impl IntoElement {
    let spread = unit * 0.14;
    let hx = cap.x * unit - spread;
    let hy = cap.y * unit - spread;
    let hw = cap.width * unit + spread * 2.0;
    let hh = unit + spread * 2.0;

    let core_bleed = unit * 0.02;
    let cx = cap.x * unit - core_bleed;
    let cy = cap.y * unit - core_bleed;
    let cw = cap.width * unit + core_bleed * 2.0;
    let ch = unit + core_bleed * 2.0;

    let mut group = div().absolute().left(px(0.)).top(px(0.));
    if let Some(halo) = visual.halo_rgba {
        group = group.child(
            div()
                .absolute()
                .left(px(hx))
                .top(px(hy))
                .w(px(hw))
                .h(px(hh))
                .rounded(px(unit * 0.26))
                .bg(rgba(halo)),
        );
    }
    if let Some(core) = visual.core_rgba {
        group = group.child(
            div()
                .absolute()
                .left(px(cx))
                .top(px(cy))
                .w(px(cw))
                .h(px(ch))
                .rounded(px(unit * 0.15))
                .bg(rgba(core)),
        );
    }
    group
}

/// Dibuja la tecla negra con hueco estrecho, cara grande y faldón discreto abajo.
fn render_cap(cap: &Cap, visual: KeyVisual, unit: f32) -> impl IntoElement {
    // Hueco estrecho (~3-5 px entre teclas vecinas) para que la luz parezca continua.
    let gap = (unit * 0.034).clamp(1.4, 2.8);
    let x = cap.x * unit + gap;
    let y = cap.y * unit + gap;
    let w = (cap.width * unit - gap * 2.0).max(8.0);
    let h = (unit - gap * 2.0).max(8.0);

    // Cara superior amplia; el faldón asoma poco a los lados y algo más abajo.
    let inset_x = (unit * 0.048).clamp(1.5, 4.0);
    let inset_top = (unit * 0.032).clamp(1.0, 2.6);
    let inset_bottom = (unit * 0.10).clamp(3.0, 7.5);
    let top_w = (w - inset_x * 2.0).max(4.0);
    let top_h = (h - inset_top - inset_bottom).max(4.0);

    let outer_radius = (unit * 0.12).clamp(3.0, 7.5);
    let inner_radius = (unit * 0.09).clamp(2.0, 6.0);

    let face = div()
        .absolute()
        .left(px(inset_x))
        .top(px(inset_top))
        .w(px(top_w))
        .h(px(top_h))
        .rounded(px(inner_radius))
        .bg(linear_gradient(
            180.,
            linear_color_stop(rgb(KEY_TOP_START), 0.),
            linear_color_stop(rgb(KEY_TOP_END), 1.),
        ))
        .border_t_1()
        .border_color(rgba(0xffffff1a))
        .overflow_hidden()
        .child(render_legend(cap, visual.legend_rgb, unit));

    div()
        .absolute()
        .left(px(x))
        .top(px(y))
        .w(px(w))
        .h(px(h))
        .rounded(px(outer_radius))
        .bg(rgb(KEY_SKIRT))
        .child(face)
}

fn render_legend(cap: &Cap, legend_rgb: u32, unit: f32) -> impl IntoElement {
    // Barra espaciadora: raya horizontal corta iluminada en el centro.
    if cap.label.is_empty() {
        return div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .w(px((unit * 1.15).max(26.0)))
                    .h(px((unit * 0.068).clamp(2.2, 4.0)))
                    .rounded_full()
                    .bg(rgb(legend_rgb)),
            );
    }

    // Teclas de dos símbolos ("1 !", ", <"): apilados, Shift arriba y normal abajo.
    if let Some((normal, shifted)) = cap.label.split_once(' ') {
        let font_px = (unit * 0.225).clamp(9.0, 19.0);
        let line_px = font_px + 1.5;
        return div()
            .size_full()
            .py(px((unit * 0.05).max(1.5)))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px((unit * 0.03).clamp(1.0, 2.5)))
            .font_family(FONT_DISPLAY)
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(font_px))
            .line_height(px(line_px))
            .text_color(rgb(legend_rgb))
            .child(div().whitespace_nowrap().child(shifted))
            .child(div().whitespace_nowrap().child(normal));
    }

    // Flechas y Enter usan Segoe UI Symbol para que "↵" y las flechas salgan nítidas.
    let is_symbol = matches!(cap.label, "↵" | "←" | "↑" | "↓" | "→");
    let wide_modifier = cap.width >= 1.25 && !is_symbol;
    let char_count = cap.label.chars().count();
    let font_px = if cap.label == "↵" {
        // Este glifo ocupa menos que las flechas en la misma fuente.
        (unit * 0.46).clamp(17.0, 38.0)
    } else if is_symbol {
        (unit * 0.34).clamp(13.0, 28.0)
    } else if char_count == 1 {
        (unit * 0.31).clamp(11.5, 26.0)
    } else if char_count <= 3 {
        (unit * 0.255).clamp(10.0, 21.0)
    } else {
        (unit * 0.225).clamp(9.5, 19.0)
    };
    let font_family = if is_symbol { FONT_SYMBOL } else { FONT_DISPLAY };

    let row = div()
        .w_full()
        .when(!is_symbol, |el| el.pt(px((unit * 0.07).max(2.0))))
        .flex()
        .items_center()
        .when(wide_modifier, |el| el.pl(px((unit * 0.11).max(3.5))))
        .when(!wide_modifier, |el| el.justify_center())
        .font_family(font_family)
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(font_px))
        .line_height(px(font_px + 2.0))
        .whitespace_nowrap()
        .text_color(rgb(legend_rgb))
        .child(cap.label);

    div()
        .size_full()
        .flex()
        .flex_col()
        .when(is_symbol, |el| el.justify_center())
        .child(row)
}

/// Luz circular bajo la rueda metálica (pasada 1, sin `BoxShadow`).
fn render_knob_light(visual: KeyVisual, unit: f32) -> impl IntoElement {
    let halo_size = unit * 1.16;
    let core_size = unit * 0.98;
    let cx = (KNOB.x + 0.5) * unit;
    let cy = (KNOB.y + 0.5) * unit;

    let mut group = div().absolute().left(px(0.)).top(px(0.));
    if let Some(halo) = visual.halo_rgba {
        group = group.child(
            div()
                .absolute()
                .left(px(cx - halo_size * 0.5))
                .top(px(cy - halo_size * 0.5))
                .w(px(halo_size))
                .h(px(halo_size))
                .rounded_full()
                .bg(rgba(halo)),
        );
    }
    if let Some(core) = visual.core_rgba {
        group = group.child(
            div()
                .absolute()
                .left(px(cx - core_size * 0.5))
                .top(px(cy - core_size * 0.5))
                .w(px(core_size))
                .h(px(core_size))
                .rounded_full()
                .bg(rgba(core)),
        );
    }
    group
}

/// Rueda metálica oscura arriba a la derecha, con brillo superior derecho.
fn render_knob(visual: KeyVisual, unit: f32) -> impl IntoElement {
    let size = unit * 0.88;
    let offset = (unit - size) * 0.5;
    let x = KNOB.x * unit + offset;
    let y = KNOB.y * unit + offset;

    let body_size = size * 0.84;
    let body_offset = (size - body_size) * 0.5;
    let cap_size = body_size * 0.72;
    let cap_offset = (body_size - cap_size) * 0.5 - 1.0;

    let sheen = div()
        .absolute()
        .right(px(cap_size * 0.14))
        .top(px(cap_size * 0.12))
        .w(px(cap_size * 0.34))
        .h(px(cap_size * 0.24))
        .rounded_full()
        .bg(rgba(0xffffff2c));

    let inner_cap = div()
        .absolute()
        .left(px(cap_offset))
        .top(px(cap_offset))
        .w(px(cap_size))
        .h(px(cap_size))
        .rounded_full()
        .bg(linear_gradient(
            225.,
            linear_color_stop(rgb(0x3a3e47), 0.),
            linear_color_stop(rgb(0x131519), 1.),
        ))
        .border_1()
        .border_color(rgb(0x2a2d35))
        .child(sheen);

    let cylinder = div()
        .absolute()
        .left(px(body_offset))
        .top(px(body_offset))
        .w(px(body_size))
        .h(px(body_size))
        .rounded_full()
        .bg(linear_gradient(
            215.,
            linear_color_stop(rgb(0x4e525c), 0.),
            linear_color_stop(rgb(0x16181c), 1.),
        ))
        .border_1()
        .border_color(rgb(0x555a66))
        .child(inner_cap);

    let ring_border = visual.core_rgba.unwrap_or(0x23262eff);

    div()
        .absolute()
        .left(px(x))
        .top(px(y))
        .w(px(size))
        .h(px(size))
        .rounded_full()
        .bg(rgb(PLATE_BG))
        .border_1()
        .border_color(rgba(ring_border))
        .child(cylinder)
}

/// Tres pilotos decorativos (rojo, ámbar y verde) entre el bloque principal y la columna derecha.
fn render_indicators(unit: f32) -> impl IntoElement {
    let dot = (unit * 0.115).clamp(4.0, 7.5);
    let halo = dot * 1.9;
    let center_x = 15.25 * unit;
    let specs = [
        (1.66 * unit, 0xd94b4b_u32, 0xd94b4b44_u32),
        (2.04 * unit, 0xe8a838_u32, 0xe8a83844_u32),
        (2.42 * unit, 0x3ccf70_u32, 0x3ccf7044_u32),
    ];

    let mut group = div().absolute().left(px(0.)).top(px(0.));
    for (y, fill, glow) in specs {
        group = group
            .child(
                div()
                    .absolute()
                    .left(px(center_x - halo * 0.5))
                    .top(px(y - (halo - dot) * 0.5))
                    .w(px(halo))
                    .h(px(halo))
                    .rounded_full()
                    .bg(rgba(glow)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(center_x - dot * 0.5))
                    .top(px(y))
                    .w(px(dot))
                    .h(px(dot))
                    .rounded_full()
                    .bg(rgb(fill)),
            );
    }
    group
}
