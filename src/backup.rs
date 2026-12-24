//! Respaldo local del bloque de ajustes. Nunca envía datos al teclado.
use crate::console;
use crate::device::Route;
use crate::profile::{BA, Profile};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const FORMAT: &str = "rgbdragon.profile.v1";
/// Al leer solo importa la versión. El prefijo es el nombre del programa que lo guardó.
const VERSION: &str = ".profile.v1";
const MAX_FILE: u64 = 8192;

fn checksum(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub fn verify(path: &Path) -> io::Result<Profile> {
    let file = File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::other("Se esperaba un archivo."));
    }
    let mut text = Vec::new();
    file.take(MAX_FILE + 1).read_to_end(&mut text)?;
    if text.len() as u64 > MAX_FILE {
        return Err(io::Error::other("Archivo demasiado grande."));
    }
    let doc: Value = serde_json::from_slice(&text)?;
    let integrity = match (doc["route"].as_str(), doc["integrity"].as_str()) {
        (Some("usb"), Some("usb-5aa5")) => "usb-5aa5",
        (Some("2.4g"), Some("rx-0..17")) => "rx-0..17",
        (Some("2.4g"), Some("rx-0..18")) => "rx-0..18",
        (Some("2.4g"), Some("rx-undetermined")) => "rx-undetermined",
        _ => return Err(io::Error::other("Transporte o integridad no reconocidos.")),
    };
    let bytes: Vec<u8> = serde_json::from_value(doc["profile"].clone())?;
    if !doc["format"].as_str().is_some_and(|f| f.ends_with(VERSION))
        || doc["signature"] != json!(BA)
        || doc["reads"] != 2
        || !doc["unix_ms"].is_u64()
        || bytes.len() != 128
        || doc["profile_sha256"] != checksum(&bytes)
        || (integrity == "usb-5aa5" && bytes[126..] != [0x5a, 0xa5])
    {
        return Err(io::Error::other(
            "Respaldo incompleto, alterado o incompatible.",
        ));
    }
    Ok(Profile {
        bytes: bytes
            .try_into()
            .map_err(|_| io::Error::other("Longitud inválida"))?,
        integrity,
    })
}

/// Comprueba el mismo tipo de publicación local antes de abrir el canal HID.
pub fn prepare(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let probe = dir.join(format!(".probe-{}", std::process::id()));
    let link = probe.with_extension("link");
    drop(File::create_new(&probe)?);
    let result = fs::hard_link(&probe, &link);
    fs::remove_file(&probe)?;
    result?;
    fs::remove_file(link)
}

fn publish(temp: &Path, path: &Path) -> io::Result<()> {
    // El temporal ya está verificado. Conservarlo si no se puede publicar.
    fs::hard_link(temp, path).map_err(|e| {
        io::Error::new(
            e.kind(),
            format!(
                "Se conserva la copia verificada en {} ({e}).",
                temp.display()
            ),
        )
    })?;
    if let Err(e) = fs::remove_file(temp) {
        console::line(format_args!(
            "Copia válida. Quedó el temporal {} ({e}).",
            temp.display()
        ));
    }
    Ok(())
}

pub fn save(dir: &Path, route: Route, p: &Profile) -> io::Result<PathBuf> {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_millis() as u64;
    let route = match route {
        Route::Usb => "usb",
        Route::Radio => "2.4g",
    };
    let doc = json!({
        "format":FORMAT, "signature":BA, "route":route, "unix_ms":ms,
        "reads":2, "profile":&p.bytes[..], "profile_sha256":checksum(&p.bytes),
        "integrity":p.integrity,
    });
    let path = dir.join(format!("k673-ba-{route}-{ms}.json"));
    let temp = path.with_extension("part");
    let mut file = File::create_new(&temp)?;
    let result = (|| -> io::Result<()> {
        file.write_all(&serde_json::to_vec(&doc)?)?;
        file.sync_all()?;
        drop(file);
        if verify(&temp)? != *p {
            return Err(io::Error::other("Falló la verificación tras guardar."));
        }
        Ok(())
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&temp);
        return Err(e);
    }
    publish(&temp, &path)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offline_backup_roundtrip_and_corruption() {
        let dir = std::env::temp_dir().join(format!(
            "rgbdragon-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        prepare(&dir).unwrap();
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        let p = Profile {
            bytes: std::array::from_fn(|i| i as u8),
            integrity: "rx-0..18",
        };
        let path = save(&dir, Route::Radio, &p).unwrap();
        assert_eq!(verify(&path).unwrap(), p);
        let another = path.with_extension("part");
        fs::copy(&path, &another).unwrap();
        assert!(publish(&another, &path).is_err());
        assert_eq!(verify(&another).unwrap(), p);
        fs::remove_file(another).unwrap();
        let mut doc: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        doc["format"] = json!("otro.profile.v1");
        fs::write(&path, serde_json::to_vec(&doc).unwrap()).unwrap();
        assert_eq!(verify(&path).unwrap(), p);
        doc["format"] = json!("rgbdragon.profile.v2");
        fs::write(&path, serde_json::to_vec(&doc).unwrap()).unwrap();
        assert!(verify(&path).is_err());
        doc["format"] = json!(FORMAT);
        doc["profile"][22] = json!(75);
        fs::write(&path, serde_json::to_vec(&doc).unwrap()).unwrap();
        assert!(verify(&path).is_err());
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
