#[cfg(any(windows, test))]
mod device;
mod lighting;
#[cfg(windows)]
mod windows;

use std::process::ExitCode;

const HELP: &str = "chofikeyboard — inspección pasiva del K673 en Windows
  devices   Lista colecciones de fabricante conocidas
  info      Contrasta los informes del receptor con la referencia
  color \"#FF0055\" --dry-run   Simula un color fijo con datos ficticios
  color \"#FF0055\" --dry-run --live   Simula un cuadro temporal USB en memoria
Sin consultas activas ni cambios de configuración.";

#[cfg(windows)]
fn inspect(info: bool) -> Result<(), String> {
    let devices = windows::devices().map_err(|e| e.to_string())?;
    if info {
        let receiver = device::receiver(&devices)?;
        println!("{receiver}");
        println!("El descriptor del receptor coincide. Enlace, variante y firmware sin verificar.");
    } else if devices.is_empty() {
        println!("Sin colecciones conocidas presentes.");
    } else {
        for device in devices {
            println!("{device}");
        }
    }
    Ok(())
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
    fn no_active_mode() {
        for args in [
            vec!["color", "#FF0055"],
            vec!["color", "#FF0055", "--apply"],
            vec!["color", "#FF0055", "--live"],
            vec!["color", "#FF0055", "--dry-run", "--apply"],
            vec!["info", "--query"],
            vec!["off"],
        ] {
            assert!(run(&args.into_iter().map(String::from).collect::<Vec<_>>()).is_err());
        }
    }
}
