//! Línea de comandos para diagnóstico y pruebas. La app con ventana es main.rs.
use chofikeyboard::{
    audio, backup, console,
    control::{Control, Mode, Settings},
    device::{self, Route},
    lighting, live, profile,
    protocol::{self, Action, Request},
    show,
};
#[cfg(windows)]
use chofikeyboard::{transport, windows};
use std::process::ExitCode;
use std::sync::Arc;

const HELP: &str = "chofikeyboard-cli — diagnóstico del K673 en Windows
  devices   Lista colecciones de fabricante conocidas
  info      Contrasta los informes del receptor con la referencia
  probe    <2.4g|usb> [--dry-run|--confirm]    Enlace por radio o presencia USB pasiva
  identify <2.4g|usb> [--dry-run|--confirm]    Firma por el transporte indicado
  profile  <2.4g|usb> [--dry-run|--confirm]    Lee dos veces y respalda el perfil BA
  verify   <respaldo.json>                    Verificación local sin HID
  compare  <primero.json> <segundo.json>      Compara dos respaldos sin HID
  live     \"#FF0055\" [--dry-run]             Simula el color temporal USB
  live     \"#FF0055\" <respaldo-usb.json> --confirm   Color temporal, 3 s como máximo
  pulse    <volumen|nivel> [--dry-run]        Muestra 10 s de color según el audio, sin teclado
  pulse    <volumen|nivel> <respaldo-usb.json> --confirm   Lo envía por USB hasta pulsar Enter
  music    <espectro|portada> [--dry-run]     Dibuja 15 s del efecto en la consola, sin teclado
  music    <espectro|portada> <respaldo-usb.json> --confirm   Lo envía por USB hasta pulsar Enter
  color    \"#FF0055\" --dry-run              Simula un color fijo con datos ficticios
Nada se envía sin --confirm. Ningún comando escribe el perfil.";

#[cfg(windows)]
fn inspect(info: bool) -> Result<(), String> {
    let devices = windows::devices().map_err(|e| e.to_string())?;
    if info {
        let receiver = device::select(&devices, Route::Radio)?;
        println!("{receiver}");
        println!(
            "El descriptor del receptor coincide. Este comando pasivo no consulta enlace, variante ni firmware."
        );
    } else if devices.is_empty() {
        println!("Sin colecciones conocidas presentes.");
    } else {
        for device in devices {
            println!("{device}");
        }
    }
    Ok(())
}

fn diagnose(args: &[String]) -> Result<(), String> {
    let route = match args.get(1).map(String::as_str) {
        Some("2.4g") => Route::Radio,
        Some("usb") => Route::Usb,
        _ => return Err("Indica exactamente un transporte: 2.4g o usb.".into()),
    };
    let action = match args[0].as_str() {
        "profile" => Action::Profile,
        "identify" => Action::Identify,
        "probe" => Action::Probe,
        _ => return Err("Operación desconocida.".into()),
    };
    match &args[2..] {
        [] => (),
        [flag] if flag == "--dry-run" => (),
        [flag] if flag == "--confirm" => return confirmed(route, action),
        _ => return Err("Parámetros inválidos. Sin envío.".into()),
    }
    println!("SIMULACIÓN · sin abrir dispositivos");
    match route {
        Route::Radio => {
            println!("Estado 2.4G {:02X?}", protocol::Request::Link.frame());
            if action != Action::Probe {
                println!(
                    "Solo si hay enlace, pausa de 1 s y luego identidad {:02X?}",
                    protocol::Request::RadioIdentity.frame()
                );
            }
        }
        Route::Usb if action != Action::Probe => println!(
            "USB Feature {:02X?} + 512 ceros, después GetFeature 06",
            &protocol::Request::UsbIdentity.frame()[..8]
        ),
        Route::Usb => println!("USB: comprobar únicamente el descriptor local."),
    }
    if action == Action::Profile {
        println!("Solo tras confirmar la firma BA, dos lecturas sin reintentos.");
        match route {
            Route::Radio => println!(
                "2.4G {:02X?} · 10 respuestas por lectura",
                Request::RadioProfile.frame()
            ),
            Route::Usb => println!(
                "USB Feature {:02X?} + 512 ceros y GetFeature 06",
                &Request::UsbProfile.frame()[..8]
            ),
        }
        println!("Se guardaría el perfil solo si las dos lecturas son válidas e iguales.");
    }
    Ok(())
}

#[cfg(windows)]
fn confirmed(route: Route, action: Action) -> Result<(), String> {
    let devices = windows::devices().map_err(|e| e.to_string())?;
    let selected = device::select(&devices, route)?;
    println!("{selected}");
    if route == Route::Usb && action == Action::Probe {
        println!("Colección USB presente. Inspección pasiva, sin informes.");
        return Ok(());
    }
    let dir = std::path::Path::new("backups");
    if action == Action::Profile {
        backup::prepare(dir)
            .map_err(|e| format!("Destino de respaldo no disponible. Sin envío. {e}"))?;
    }
    let result = transport::query(selected.clone(), route, action)?;
    if action == Action::Identify && result == protocol::Answer::Link(false) {
        return Err(format!("{result} Se omitió la identidad."));
    }
    println!("{result}");
    if let protocol::Answer::Profile(p) = &result {
        let path = backup::save(dir, route, p)
            .map_err(|e| format!("Perfil leído. Error al guardar el JSON. {e}"))?;
        println!(
            "Dos lecturas idénticas. Respaldo verificado: {}",
            path.display()
        );
    }
    Ok(())
}

#[cfg(windows)]
fn confirmed_live(plan: live::Plan) -> Result<(), String> {
    let devices = windows::devices().map_err(|e| e.to_string())?;
    let selected = device::select(&devices, Route::Usb)?;
    println!("{selected}");
    println!("{}", plan.notice());
    if plan.waits_for_enter() {
        let control = Arc::clone(plan.control());
        std::thread::spawn(move || {
            // Sin consola, la lectura termina enseguida y no se llega a enviar color.
            let _ = std::io::stdin().read_line(&mut String::new());
            control.request_stop();
        });
    }
    let outcome = transport::live(selected.clone(), plan)?
        .ok_or("Detenido antes de empezar. Sin enviar color.")?;
    if outcome.clean() {
        println!("{outcome}");
        Ok(())
    } else {
        Err(outcome.to_string())
    }
}

/// Lee el audio y calcula colores, sin abrir el teclado.
#[cfg(windows)]
fn preview_audio(mode: audio::Mode) -> Result<(), String> {
    let meter = audio::Meter::open()?;
    let mut follower = audio::Follower::new(mode);
    println!("SIMULACIÓN · azul 0, verde 50, rojo 100 · sin abrir dispositivos");
    for tick in 0..100 {
        let reading = meter.read()?;
        let [r, g, b] = follower.color(reading);
        if tick % 5 == 0 {
            println!("  {reading}  #{r:02X}{g:02X}{b:02X}");
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    println!("0 informes enviados.");
    Ok(())
}

#[cfg(not(windows))]
fn preview_audio(_: audio::Mode) -> Result<(), String> {
    Err("El audio requiere Windows.".into())
}

#[cfg(windows)]
fn preview_show(mode: Mode) -> Result<(), String> {
    show::preview(mode);
    Ok(())
}

#[cfg(not(windows))]
fn preview_show(_: Mode) -> Result<(), String> {
    Err("El audio requiere Windows.".into())
}

fn usb_backup(path: &str) -> Result<profile::Profile, String> {
    backup::verify(std::path::Path::new(path))
        .map_err(|e| format!("Respaldo no válido. Sin envío. {e}"))
}

#[cfg(not(windows))]
fn confirmed_live(_: live::Plan) -> Result<(), String> {
    Err("El color temporal requiere Windows.".into())
}

#[cfg(not(windows))]
fn confirmed(_: Route, _: Action) -> Result<(), String> {
    Err("La identificación requiere Windows.".into())
}

#[cfg(not(windows))]
fn inspect(_: bool) -> Result<(), String> {
    Err("La inspección requiere Windows.".into())
}

fn run(args: &[String]) -> Result<(), String> {
    match args {
        [] => println!("{HELP}"),
        [arg] if matches!(arg.as_str(), "help" | "-h" | "--help") => println!("{HELP}"),
        [arg] if arg == "devices" => return inspect(false),
        [arg] if arg == "info" => return inspect(true),
        [arg, ..] if matches!(arg.as_str(), "identify" | "probe" | "profile") => {
            return diagnose(args);
        }
        [arg, path] if arg == "verify" => {
            let p = backup::verify(std::path::Path::new(path)).map_err(|e| e.to_string())?;
            println!("Respaldo local válido. SHA-256 del perfil correcto.\n{p}");
        }
        [arg, left, right] if arg == "compare" => {
            let a = backup::verify(std::path::Path::new(left))
                .map_err(|e| format!("Primer archivo inválido. {e}"))?;
            let b = backup::verify(std::path::Path::new(right))
                .map_err(|e| format!("Segundo archivo inválido. {e}"))?;
            let diffs = a.differences(&b);
            println!("Ambos respaldos verificados localmente. Sin acceso HID.");
            println!(
                "Coinciden {} de 128 bytes. Índices desde cero, valores en hexadecimal.",
                profile::BLOCK_SIZE - diffs.len()
            );
            for (i, first, second) in diffs {
                println!("  [{i}] {first:02X} → {second:02X}");
            }
            println!(
                "La comparación no autoriza una restauración ni demuestra que los perfiles sean intercambiables."
            );
        }
        [command, color, flag] if command == "color" && flag == "--dry-run" => {
            lighting::dry_run(color)?;
        }
        [command, color] if command == "live" => live::preview(color)?,
        [command, color, flag] if command == "live" && flag == "--dry-run" => {
            live::preview(color)?;
        }
        [command, color, path, flag] if command == "live" && flag == "--confirm" => {
            return confirmed_live(live::Plan::color(color, usb_backup(path)?)?);
        }
        [command, mode] if command == "pulse" => preview_audio(audio::Mode::parse(mode)?)?,
        [command, mode, flag] if command == "pulse" && flag == "--dry-run" => {
            preview_audio(audio::Mode::parse(mode)?)?;
        }
        [command, mode, path, flag] if command == "pulse" && flag == "--confirm" => {
            let mode = audio::Mode::parse(mode)?;
            return confirmed_live(live::Plan::audio(mode, usb_backup(path)?)?);
        }
        [command, mode] if command == "music" => preview_show(Mode::parse(mode)?)?,
        [command, mode, flag] if command == "music" && flag == "--dry-run" => {
            preview_show(Mode::parse(mode)?)?;
        }
        [command, mode, path, flag] if command == "music" && flag == "--confirm" => {
            let mode = Mode::parse(mode)?;
            let settings = Settings {
                mode,
                ..Settings::default()
            };
            let control = Arc::new(Control::new(settings));
            return confirmed_live(live::Plan::show(control, usb_backup(path)?)?);
        }
        _ => return Err(format!("Comando no admitido.\n{HELP}")),
    }
    Ok(())
}

fn main() -> ExitCode {
    console::enable();
    match run(&std::env::args().skip(1).collect::<Vec<_>>()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reject_writes_or_ambiguous_consent() {
        for args in [
            vec!["color", "#FF0055"],
            vec!["color", "#FF0055", "--apply"],
            vec!["color", "#FF0055", "--live"],
            vec!["color", "#FF0055", "--dry-run", "--apply"],
            vec!["live", "#FF0055", "--confirm"],
            vec!["live", "#FF0055", "--dry-run", "--confirm"],
            vec!["live", "#FF0055", "no-existe.json", "--confirm"],
            vec!["live", "#FF0055", "a.json", "--confirm", "--confirm"],
            vec!["live", "rojo"],
            vec!["pulse"],
            vec!["pulse", "todo"],
            vec!["pulse", "volumen", "--confirm"],
            vec!["pulse", "volumen", "no-existe.json", "--confirm"],
            vec!["pulse", "nivel", "--dry-run", "--confirm"],
            vec!["music"],
            vec!["music", "todo"],
            vec!["music", "espectro", "--confirm"],
            vec!["music", "portada", "no-existe.json", "--confirm"],
            vec!["info", "--query"],
            vec!["off"],
            vec!["identify", "--confirm"],
            vec!["probe", "all", "--confirm"],
            vec!["identify", "usb", "--dry-run", "--confirm"],
            vec!["identify", "2.4g", "--confirm", "--confirm"],
            vec!["identify", "usb", "--raw"],
            vec!["profile", "usb", "--confirm", "--dry-run"],
            vec!["profile", "--confirm"],
            vec!["profile", "2.4g", "--apply"],
            vec!["compare", "a.json", "b.json", "--confirm"],
            vec!["verify", "a.json", "--confirm"],
        ] {
            assert!(run(&args.into_iter().map(String::from).collect::<Vec<_>>()).is_err());
        }
    }
}
