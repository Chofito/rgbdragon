//! Mensajes de diagnóstico para la línea de comandos. La app no los activa: escribir en
//! una salida que nadie lee podría bloquear o interrumpir el hilo que transmite.
use std::fmt::Arguments;
use std::io::{Write, stderr};
use std::sync::atomic::{AtomicBool, Ordering};

static ENABLED: AtomicBool = AtomicBool::new(false);

pub fn enable() {
    ENABLED.store(true, Ordering::Relaxed);
}

/// Un fallo al escribir se ignora. `eprint!` detendría el programa.
pub fn write(text: Arguments) {
    if ENABLED.load(Ordering::Relaxed) {
        let _ = stderr().write_fmt(text);
    }
}

pub fn line(text: Arguments) {
    write(format_args!("{text}\n"));
}
