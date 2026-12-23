//! Únicas consultas permitidas. Sin campos editables ni operaciones de configuración.
//! Radio según Keyboard.swift de A7ALABS (MIT). USB según las fuentes de INVESTIGATION.md.
use crate::device::Route;
use crate::profile::Profile;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Probe,
    Identify,
    Profile,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Link,
    RadioIdentity,
    UsbIdentity,
    RadioProfile,
    UsbProfile,
}

const LINK: [u8; 20] = [
    0x13, 7, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x1b,
];
const RADIO_ID: [u8; 20] = [
    0x13, 5, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x19,
];
const USB_HEADER: [u8; 8] = [6, 0x82, 1, 0, 1, 0, 6, 0];
const RADIO_PROFILE: [u8; 20] = [
    0x13, 0x44, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x58,
];
const USB_PROFILE: [u8; 520] = {
    let mut bytes = [0; 520];
    bytes[0] = 6;
    bytes[1] = 0x84;
    bytes[4] = 1;
    bytes[6] = 128;
    bytes
};
const USB_ID: [u8; 520] = {
    let mut bytes = [0; 520];
    bytes[0] = 6;
    bytes[1] = 0x82;
    bytes[2] = 1;
    bytes[4] = 1;
    bytes[6] = 6;
    bytes
};

impl Request {
    pub fn route(self) -> Route {
        match self {
            Self::Link | Self::RadioIdentity | Self::RadioProfile => Route::Radio,
            Self::UsbIdentity | Self::UsbProfile => Route::Usb,
        }
    }

    pub fn frame(self) -> &'static [u8] {
        match self {
            Self::Link => &LINK,
            Self::RadioIdentity => &RADIO_ID,
            Self::UsbIdentity => &USB_ID,
            Self::RadioProfile => &RADIO_PROFILE,
            Self::UsbProfile => &USB_PROFILE,
        }
    }

    pub fn validate(self, route: Route, bytes: &[u8]) -> Result<(), String> {
        if self.route() != route || bytes != self.frame() {
            return Err("Consulta o transporte fuera de la lista permitida.".into());
        }
        let valid = match self {
            Self::UsbIdentity => bytes[..8] == USB_HEADER && bytes[8..].iter().all(|&b| b == 0),
            Self::UsbProfile => {
                bytes[..8] == [6, 0x84, 0, 0, 1, 0, 128, 0] && bytes[8..].iter().all(|&b| b == 0)
            }
            Self::RadioProfile => {
                bytes[..3] == [0x13, 0x44, 1]
                    && bytes[3..19].iter().all(|&b| b == 0)
                    && checksum_ok(bytes)
            }
            Self::Link | Self::RadioIdentity => {
                let command = if self == Self::Link { 7 } else { 5 };
                bytes[..3] == [0x13, command, 1]
                    && bytes[3..19].iter().all(|&b| b == 0)
                    && checksum_ok(bytes)
            }
        };
        if !valid {
            return Err("Consulta inválida.".into());
        }
        Ok(())
    }
}

// Solo se aceptan respuestas en que las dos fórmulas documentadas coinciden.
fn checksum_ok(bytes: &[u8]) -> bool {
    bytes.len() == 20
        && bytes[18] == 0
        && bytes[..18].iter().copied().fold(0u8, u8::wrapping_add) == bytes[19]
}

#[derive(Debug, PartialEq, Eq)]
pub enum Answer {
    Link(bool),
    Profile(Profile),
    Identity {
        signature: [u8; 6],
        version_bytes: Option<[u8; 2]>,
    },
}

impl fmt::Display for Answer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Answer::Profile(p) => p.fmt(f),
            Answer::Link(true) => f.write_str("Enlace de 2.4 GHz activo."),
            Answer::Link(false) => f.write_str("Receptor presente, teclado sin enlace de 2.4 GHz."),
            Answer::Identity {
                signature,
                version_bytes,
            } => {
                let label = if signature[5] == 0x73 {
                    "PRO"
                } else {
                    "PRO-MAX"
                };
                write!(
                    f,
                    "Firma {signature:02X?} · coincide con {label} según KB.ini."
                )?;
                if let Some([a, b]) = version_bytes {
                    write!(
                        f,
                        " Versión según A7ALABS: {a:02X}{b:02X} (interpretación sin confirmar)."
                    )?;
                }
                Ok(())
            }
        }
    }
}

fn identity(bytes: &[u8], version_bytes: Option<[u8; 2]>) -> Result<Answer, String> {
    let signature: [u8; 6] = bytes.try_into().map_err(|_| "Firma incompleta.")?;
    if !matches!(signature, [3, 0, 0, 0, 0, 0x73 | 0xba]) {
        return Err(format!(
            "Firma desconocida {signature:02X?}. Se detuvo la consulta."
        ));
    }
    Ok(Answer::Identity {
        signature,
        version_bytes,
    })
}

fn parse(req: Request, reply: &[u8]) -> Result<Answer, String> {
    if matches!(req, Request::RadioProfile | Request::UsbProfile) {
        return Err("El perfil requiere dos bloques validados.".into());
    }
    if req == Request::UsbIdentity {
        if reply.len() != 520 || reply[..8] != USB_HEADER {
            return Err("Respuesta USB sin la cabecera de identidad esperada.".into());
        }
        return identity(&reply[8..14], None);
    }
    if !checksum_ok(reply) || reply[..4] != req.frame()[..4] || !(1..=14).contains(&reply[4]) {
        return Err("Respuesta de radio inválida o rechazada. Sin reenvío.".into());
    }
    if req == Request::Link {
        if reply[4] != 1 || reply[5] > 1 {
            return Err(
                "Formato de estado diferente al observado. Sin consulta de identidad.".into(),
            );
        }
        return Ok(Answer::Link(reply[5] == 1));
    }
    if reply[4] != 10 {
        return Err("Longitud de identidad de radio inesperada.".into());
    }
    identity(&reply[5..11], Some([reply[13], reply[14]]))
}

/// No se lee el perfil de variantes no verificadas ni se repite una consulta fallida.
pub fn session(
    route: Route,
    action: Action,
    mut exchange: impl FnMut(Request) -> Result<Vec<u8>, String>,
) -> Result<Answer, String> {
    let result = run(route, action != Action::Probe, &mut exchange)?;
    if action != Action::Profile {
        return Ok(result);
    }
    match result {
        Answer::Identity {
            signature: crate::profile::BA,
            ..
        } => (),
        Answer::Link(false) => return Err("Receptor sin enlace. Perfil omitido.".into()),
        _ => return Err("Solo se admite la variante BA para respaldos.".into()),
    }
    let req = match route {
        Route::Usb => Request::UsbProfile,
        Route::Radio => Request::RadioProfile,
    };
    let first = crate::profile::decode(route, &exchange(req)?)?;
    let second = crate::profile::decode(route, &exchange(req)?)?;
    if first != second {
        return Err("Las dos lecturas no coinciden. Sin respaldo.".into());
    }
    Ok(Answer::Profile(first))
}

/// Un intercambio por solicitud. La misma sesión de radio debe confirmar el enlace.
pub fn run(
    route: Route,
    identify: bool,
    mut exchange: impl FnMut(Request) -> Result<Vec<u8>, String>,
) -> Result<Answer, String> {
    let mut ask = |req: Request| parse(req, &exchange(req)?);
    match route {
        Route::Usb if identify => ask(Request::UsbIdentity),
        Route::Usb => Err("El sondeo USB es pasivo.".into()),
        Route::Radio => {
            let link = ask(Request::Link)?;
            if !identify || link == Answer::Link(false) {
                return Ok(link);
            }
            ask(Request::RadioIdentity)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(online: bool) -> Vec<u8> {
        let mut bytes = LINK.to_vec();
        bytes[4] = 1;
        bytes[5] = u8::from(online);
        bytes[19] = 0x1c + bytes[5];
        bytes
    }

    #[test]
    fn only_exact_requests_on_their_own_route() {
        for req in [
            Request::Link,
            Request::RadioIdentity,
            Request::UsbIdentity,
            Request::RadioProfile,
            Request::UsbProfile,
        ] {
            assert!(req.validate(req.route(), req.frame()).is_ok());
            for route in [Route::Usb, Route::Radio] {
                assert_eq!(
                    req.validate(route, req.frame()).is_ok(),
                    req.route() == route
                );
            }
            for i in 0..req.frame().len() {
                let mut bad = req.frame().to_vec();
                bad[i] ^= 1;
                assert!(req.validate(req.route(), &bad).is_err());
            }
        }
    }

    #[test]
    fn offline_and_errors_never_trigger_a_second_request() {
        for reply in [Ok(status(false)), Err("timeout".into()), Ok(vec![])] {
            let mut log = Vec::new();
            let result = run(Route::Radio, true, |req| {
                log.push(req);
                reply.clone()
            });
            assert_eq!(log, [Request::Link]);
            if reply == Ok(status(false)) {
                assert_eq!(result, Ok(Answer::Link(false)));
            } else {
                assert!(result.is_err());
            }
        }
    }

    #[test]
    fn recorded_link_and_usb_signature() {
        // Primeras respuestas en la unidad local. USB solo conserva los 14 bytes pertinentes.
        let link = [
            0x13, 7, 1, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x1d,
        ];
        let mut log = vec![];
        let result = run(Route::Radio, false, |r| {
            log.push(r);
            Ok(link.to_vec())
        });
        assert_eq!(result, Ok(Answer::Link(true)));
        assert_eq!(log, [Request::Link]);
        let mut usb = [0; 520];
        usb[..14].copy_from_slice(&[6, 0x82, 1, 0, 1, 0, 6, 0, 3, 0, 0, 0, 0, 0xba]);
        assert_eq!(
            parse(Request::UsbIdentity, &usb),
            Ok(Answer::Identity {
                signature: [3, 0, 0, 0, 0, 0xba],
                version_bytes: None
            })
        );
    }

    #[test]
    fn unusual_link_is_not_permission_for_identity() {
        for index in [4, 5] {
            let mut response = status(true);
            response[index] = 2;
            response[19] = 0x1e;
            let mut calls = 0;
            assert!(
                run(Route::Radio, true, |_| {
                    calls += 1;
                    Ok(response.clone())
                })
                .is_err()
            );
            assert_eq!(calls, 1);
        }
    }

    #[test]
    fn radio_identity_follows_valid_link_only() {
        let mut log = Vec::new();
        let result = run(Route::Radio, true, |q| {
            log.push(q);
            match q {
                Request::Link => Ok(status(true)),
                // Respuesta real por radio del segundo intento en esta unidad.
                // Coincide exactamente con la captura pública independiente.
                Request::RadioIdentity => Ok(vec![
                    0x13, 5, 1, 0, 10, 3, 0, 0, 0, 0, 0xba, 0, 0, 0x10, 0, 0, 0, 0, 0, 0xf0,
                ]),
                _ => panic!(),
            }
        });
        assert_eq!(log, [Request::Link, Request::RadioIdentity]);
        assert_eq!(
            result.unwrap(),
            Answer::Identity {
                signature: [3, 0, 0, 0, 0, 0xba],
                version_bytes: Some([16, 0])
            }
        );
    }

    #[test]
    fn timeout_after_link_does_not_repeat_identity() {
        let mut log = Vec::new();
        let result = run(Route::Radio, true, |req| {
            log.push(req);
            match req {
                Request::Link => Ok(status(true)),
                Request::RadioIdentity => Err("timeout".into()),
                _ => panic!(),
            }
        });
        assert_eq!(log, [Request::Link, Request::RadioIdentity]);
        assert_eq!(result, Err("timeout".into()));
    }

    #[test]
    fn profile_stops_at_failure_or_non_ba_identity() {
        for (model, expected) in [(0xba, 2), (0x73, 1)] {
            let mut log = vec![];
            let result = session(Route::Usb, Action::Profile, |req| {
                log.push(req);
                if req == Request::UsbIdentity {
                    let mut id = USB_ID.to_vec();
                    id[8] = 3;
                    id[13] = model;
                    Ok(id)
                } else {
                    assert_eq!(req, Request::UsbProfile);
                    Err("timeout".into())
                }
            });
            assert!(result.is_err());
            assert_eq!(log.len(), expected);
        }
    }

    #[test]
    fn require_identical_radio_profiles_including_unchecked_bytes() {
        for change in [false, true] {
            let mut log = vec![];
            let result = session(Route::Radio, Action::Profile, |q| {
                log.push(q);
                match q {
                    Request::Link => Ok(status(true)),
                    Request::RadioIdentity => Ok(vec![
                        0x13, 5, 1, 0, 10, 3, 0, 0, 0, 0, 0xba, 0, 0, 0x10, 0, 0, 0, 0, 0, 0xf0,
                    ]),
                    Request::RadioProfile => {
                        let mut data = [1; 128];
                        if log.len() == 4 && change {
                            data[13] = 2;
                        }
                        Ok(crate::profile::simulated_radio(&data, false))
                    }
                    _ => panic!(),
                }
            });
            assert_eq!(
                log,
                [
                    Request::Link,
                    Request::RadioIdentity,
                    Request::RadioProfile,
                    Request::RadioProfile
                ]
            );
            assert_eq!(result.is_ok(), !change);
        }
    }

    #[test]
    fn two_usb_profiles_follow_ba_identity() {
        let mut log = vec![];
        let answer = session(Route::Usb, Action::Profile, |q| {
            log.push(q);
            let mut reply = q.frame().to_vec();
            match q {
                Request::UsbIdentity => reply[8..14].copy_from_slice(&crate::profile::BA),
                Request::UsbProfile => reply[134..136].copy_from_slice(&[0x5a, 0xa5]),
                _ => panic!(),
            }
            Ok(reply)
        });
        assert!(matches!(answer, Ok(Answer::Profile(_))));
        assert_eq!(
            log,
            [
                Request::UsbIdentity,
                Request::UsbProfile,
                Request::UsbProfile
            ]
        );
    }

    #[test]
    fn reject_corruption_nak_and_unrelated_frames() {
        for index in [0, 1, 2, 3, 4, 18, 19] {
            let mut bad = status(true);
            bad[index] ^= 0x80;
            if index != 19 {
                bad[19] = bad[..19].iter().copied().fold(0u8, u8::wrapping_add);
            }
            assert!(parse(Request::Link, &bad).is_err());
        }
        for n in 0..20 {
            assert!(parse(Request::Link, &status(true)[..n]).is_err());
        }
    }

    #[test]
    fn usb_never_sends_a_radio_query() {
        let mut log = Vec::new();
        let mut reply = USB_ID.to_vec();
        reply[8] = 3;
        reply[13] = 0x73;
        let result = run(Route::Usb, true, |q| {
            log.push(q);
            Ok(reply.clone())
        });
        assert_eq!(log, [Request::UsbIdentity]);
        assert_eq!(
            result.unwrap(),
            Answer::Identity {
                signature: [3, 0, 0, 0, 0, 0x73],
                version_bytes: None
            }
        );
        for n in 0..520 {
            assert!(parse(Request::UsbIdentity, &reply[..n]).is_err());
        }
        reply[13] = 0x19;
        assert!(parse(Request::UsbIdentity, &reply).is_err());
        reply[13] = 0xba;
        reply[1] = 0x84;
        assert!(parse(Request::UsbIdentity, &reply).is_err());
        assert!(run(Route::Usb, false, |_| panic!()).is_err());
    }
}
