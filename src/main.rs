mod device;
mod lighting;
mod protocol;
#[cfg(windows)]
mod transport;
#[cfg(windows)]
mod windows;

use device::Route;
use std::process::ExitCode;

const HELP: &str = "chofikeyboard — diagnóstico del K673 en Windows
  devices   Lista colecciones de fabricante conocidas
  info      Contrasta los informes del receptor con la referencia
  probe    <2.4g|usb> [--dry-run|--confirm]    Enlace por radio o presencia USB pasiva
  identify <2.4g|usb> [--dry-run|--confirm]    Firma por el transporte indicado
  color \"#FF0055\" --dry-run   Simula un color fijo con datos ficticios
  color \"#FF0055\" --dry-run --live   Simula un cuadro temporal USB en memoria
Las consultas se simulan salvo con --confirm. No se pueden modificar ajustes.";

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
    let identify = args[0] == "identify";
    match &args[2..] {
        [] => (),
        [flag] if flag == "--dry-run" => (),
        [flag] if flag == "--confirm" => return confirmed(route, identify),
        _ => return Err("Parámetros inválidos. Sin envío.".into()),
    }
    println!("SIMULACIÓN · sin abrir dispositivos");
    match route {
        Route::Radio => {
            println!("Estado 2.4G {:02X?}", protocol::Request::Link.frame());
            if identify {
                println!(
                    "Solo si hay enlace, pausa de 1 s y luego identidad {:02X?}",
                    protocol::Request::RadioIdentity.frame()
                );
            }
        }
        Route::Usb if identify => println!(
            "USB Feature {:02X?} + 512 ceros, después GetFeature 06",
            &protocol::Request::UsbIdentity.frame()[..8]
        ),
        Route::Usb => println!("USB: comprobar únicamente el descriptor local."),
    }
    Ok(())
}

#[cfg(windows)]
fn confirmed(route: Route, identify: bool) -> Result<(), String> {
    let devices = windows::devices().map_err(|e| e.to_string())?;
    let selected = device::select(&devices, route)?;
    println!("{selected}");
    if route == Route::Usb && !identify {
        println!("Colección USB presente. Inspección pasiva, sin informes.");
        return Ok(());
    }
    let result = transport::query(selected.clone(), route, identify)?;
    if identify && result == protocol::Answer::Link(false) {
        return Err(format!("{result} Se omitió la identidad."));
    }
    println!("{result}");
    Ok(())
}

#[cfg(not(windows))]
fn confirmed(_: Route, _: bool) -> Result<(), String> {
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
        [arg, ..] if arg == "identify" || arg == "probe" => return diagnose(args),
        [command, color, flag] if command == "color" && flag == "--dry-run" => {
            lighting::dry_run(color)?;
        }
        [command, color, a, b]
            if command == "color"
                && matches!(
                    (a.as_str(), b.as_str()),
                    ("--dry-run", "--live") | ("--live", "--dry-run")
                ) =>
        {
            lighting::preview_live(color)?;
        }
        _ => return Err(format!("Comando no admitido.\n{HELP}")),
    }
    Ok(())
}

fn main() -> ExitCode {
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
            vec!["info", "--query"],
            vec!["off"],
            vec!["identify", "--confirm"],
            vec!["probe", "all", "--confirm"],
            vec!["identify", "usb", "--dry-run", "--confirm"],
            vec!["identify", "2.4g", "--confirm", "--confirm"],
            vec!["identify", "usb", "--raw"],
        ] {
            assert!(run(&args.into_iter().map(String::from).collect::<Vec<_>>()).is_err());
        }
    }
}
