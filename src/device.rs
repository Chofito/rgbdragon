//! Identificación conservadora de colecciones. Sin selección automática entre transportes.
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Channel {
    Receiver,
    ReceiverOther,
    Usb03,
    Usb05,
    Usb06,
}

impl Channel {
    pub fn identity(self) -> (&'static str, u16, u16) {
        match self {
            Self::Receiver => ("3554:FA09 MI_01 COL01", 0xff02, 2),
            Self::ReceiverOther => ("3554:FA09 MI_01 COL06", 0xff04, 2),
            Self::Usb03 => ("258A:010C MI_01 COL03", 0xff00, 1),
            Self::Usb05 => ("258A:010C MI_01 COL05", 0xff00, 1),
            Self::Usb06 => ("258A:010C MI_01 COL06", 0xff00, 1),
        }
    }

    // Coincidencia exacta del identificador PnP, sin interpretar la ruta simbólica.
    pub fn from_instance(instance: &str) -> Option<Self> {
        let mut fields = instance.split('\\');
        if !fields.next()?.eq_ignore_ascii_case("HID") {
            return None;
        }
        let id = fields.next()?.to_ascii_uppercase();
        if fields.next()?.is_empty() || fields.next().is_some() {
            return None;
        }
        match id.as_str() {
            "VID_3554&PID_FA09&MI_01&COL01" => Some(Self::Receiver),
            "VID_3554&PID_FA09&MI_01&COL06" => Some(Self::ReceiverOther),
            "VID_258A&PID_010C&MI_01&COL03" => Some(Self::Usb03),
            "VID_258A&PID_010C&MI_01&COL05" => Some(Self::Usb05),
            "VID_258A&PID_010C&MI_01&COL06" => Some(Self::Usb06),
            _ => None,
        }
    }

    pub fn matches_usage(self, hardware_ids: &[String]) -> bool {
        let (_, page, usage) = self.identity();
        let expected = format!("HID_DEVICE_UP:{page:04X}_U:{usage:04X}");
        hardware_ids
            .iter()
            .any(|id| id.eq_ignore_ascii_case(&expected))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reports {
    pub bytes: u16,
    pub ids: Vec<u8>,
}

impl fmt::Display for Reports {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.bytes == 0 {
            return f.write_str("-");
        }
        write!(f, "{} B ID {:02X?}", self.bytes, self.ids)
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Device {
    // Ruta UTF-16 devuelta por CM, con NUL. No se imprime ni se acepta por CLI.
    pub path: Vec<u16>,
    pub channel: Channel,
    pub input: Reports,
    pub output: Reports,
    pub feature: Reports,
}

impl fmt::Display for Device {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (label, page, usage) = self.channel.identity();
        write!(
            f,
            "{label}  {page:04X}:{usage:04X}  IN {}  OUT {}  FEATURE {}",
            self.input, self.output, self.feature
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    Radio,
    Usb,
}

impl Route {
    pub fn attributes(self) -> (u16, u16, u16) {
        match self {
            Self::Radio => (0x3554, 0xfa09, 0x0102),
            Self::Usb => (0x258a, 0x010c, 0x2001),
        }
    }

    fn channel(self) -> Channel {
        match self {
            Self::Radio => Channel::Receiver,
            Self::Usb => Channel::Usb06,
        }
    }
}

/// No usar el primero de varios dispositivos ni cambiar de transporte.
pub fn select(devices: &[Device], route: Route) -> Result<&Device, &'static str> {
    let mut candidates = devices.iter().filter(|d| d.channel == route.channel());
    let d = candidates
        .next()
        .ok_or("No se encontró la colección de fabricante solicitada.")?;
    if candidates.next().is_some() {
        return Err("Hay varios candidatos. No se seleccionó ninguno.");
    }
    let report = |bytes, id| Reports {
        bytes,
        ids: vec![id],
    };
    let (input, output, feature) = match route {
        Route::Radio => (report(20, 0x13), report(20, 0x13), Reports::default()),
        Route::Usb => (report(8, 6), Reports::default(), report(520, 6)),
    };
    if d.input != input || d.output != output || d.feature != feature {
        return Err("El descriptor difiere del observado en la investigación.");
    }
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn receiver(devices: &[Device]) -> Result<&Device, &'static str> {
        select(devices, Route::Radio)
    }

    fn simulated() -> Device {
        let io = Reports {
            bytes: 20,
            ids: vec![0x13],
        };
        Device {
            path: vec![],
            channel: Channel::Receiver,
            input: io.clone(),
            output: io,
            feature: Reports::default(),
        }
    }

    #[test]
    fn usb_requires_one_matching_feature_collection() {
        let usb = Device {
            path: vec![],
            channel: Channel::Usb06,
            input: Reports {
                bytes: 8,
                ids: vec![6],
            },
            output: Reports::default(),
            feature: Reports {
                bytes: 520,
                ids: vec![6],
            },
        };
        assert!(select(&[simulated(), usb.clone()], Route::Usb).is_ok());
        assert!(select(&[usb.clone(), usb.clone()], Route::Usb).is_err());
        assert!(select(&[simulated()], Route::Usb).is_err());
        let mut bad = usb.clone();
        bad.feature.bytes = 519;
        assert!(select(&[bad], Route::Usb).is_err());
        let mut bad = usb;
        bad.channel = Channel::Usb05;
        assert!(select(&[bad], Route::Usb).is_err());
    }

    #[test]
    fn exact_instance_and_usage_required() {
        let key = r"HID\VID_3554&PID_FA09&MI_01&Col01\test";
        assert_eq!(Channel::from_instance(key), Some(Channel::Receiver));
        for invalid in ["MI_00&COL01", "MI_01&COL04", "MI_01&COL010", "MI_01&COL05"] {
            assert!(Channel::from_instance(&key.replace("MI_01&Col01", invalid)).is_none());
        }
        assert!(!Channel::Receiver.matches_usage(&["HID_DEVICE_UP:0001_U:0006".into()]));
        assert!(Channel::Receiver.matches_usage(&["HID_DEVICE_UP:FF02_U:0002".into()]));
    }

    #[test]
    fn no_fallback_or_ambiguous_receiver() {
        let mut others = [
            Channel::Usb03,
            Channel::Usb05,
            Channel::Usb06,
            Channel::ReceiverOther,
        ]
        .map(|channel| Device {
            channel,
            ..simulated()
        })
        .to_vec();
        assert!(receiver(&[]).is_err());
        assert!(receiver(&others).is_err());
        others.push(simulated());
        assert!(receiver(&others).is_ok());
        others.push(simulated());
        assert!(receiver(&others).is_err());
    }

    #[test]
    fn unexpected_reports_are_rejected() {
        let mut bad = simulated();
        bad.output.bytes = 19;
        assert!(receiver(&[bad]).is_err());
        let mut bad = simulated();
        bad.input.ids.push(0x14);
        assert!(receiver(&[bad]).is_err());
        let mut bad = simulated();
        bad.feature.bytes = 520;
        assert!(receiver(&[bad]).is_err());
    }
}
