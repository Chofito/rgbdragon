//! La app con ventana. La línea de comandos está en cli.rs.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ui;

use std::cell::RefCell;
use std::rc::Rc;

use chofikeyboard::engine::Engine;
use gpui::{App, Bounds, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px, size};

fn main() {
    let simulated = std::env::args().any(|arg| arg == "--simular");
    let (engine, title) = if simulated {
        (Engine::simulated(), "chofikeyboard (simulación)")
    } else {
        (Engine::new(), "chofikeyboard")
    };
    let engine = Rc::new(RefCell::new(engine));
    let ui_engine = Rc::clone(&engine);

    gpui_platform::application().run(move |cx: &mut App| {
        ui::bind_keys(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let bounds = Bounds::centered(None, size(px(1060.), px(660.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some(title.into()),
                    ..Default::default()
                }),
                window_min_size: Some(size(px(920.), px(580.))),
                ..Default::default()
            },
            move |window, cx| cx.new(|cx| ui::Panel::new(ui_engine, window, cx)),
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });

    // Al cerrar la ventana, devolvemos el teclado a su efecto normal de forma ordenada.
    engine.borrow_mut().finish();
}
