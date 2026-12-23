//! Solo enumeración PnP y análisis de las capacidades que Windows ya conoce.
//! No solicita permisos de lectura/escritura, cadenas USB ni informes HID.
use crate::device::{Channel, Device, Reports};
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::null;
use windows_sys::Win32::Devices::{
    DeviceAndDriverInstallation::*, HumanInterfaceDevice::*, Properties::*,
};
use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};

fn cm(status: CONFIGRET) -> io::Result<()> {
    if status == CR_SUCCESS {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "Error de inventario PnP 0x{status:08X}. Repite la inspección."
        )))
    }
}

fn hid(status: i32) -> io::Result<()> {
    if status == HIDP_STATUS_SUCCESS {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "Error de descriptor HID 0x{status:08X}"
        )))
    }
}

pub fn devices() -> io::Result<Vec<Device>> {
    let mut guid = windows_sys::core::GUID::default();
    let mut size = 0;
    let flags = CM_GET_DEVICE_INTERFACE_LIST_PRESENT;
    // SAFETY: buffers propios del tamaño indicado por CM, sin filtros por instancia.
    unsafe {
        HidD_GetHidGuid(&mut guid);
        cm(CM_Get_Device_Interface_List_SizeW(
            &mut size,
            &guid,
            null(),
            flags,
        ))?;
    }
    let mut list = vec![0u16; size as usize];
    // SAFETY: CM recibe la capacidad en caracteres. Si cambia la lista, se aborta.
    unsafe {
        cm(CM_Get_Device_Interface_ListW(
            &guid,
            null(),
            list.as_mut_ptr(),
            size,
            flags,
        ))?;
    }
    let mut found = Vec::new();
    for path in list
        .split_inclusive(|c| *c == 0)
        .take_while(|p| p.len() > 1)
    {
        if path.last() != Some(&0) {
            return Err(io::Error::other("Ruta HID truncada"));
        }
        if let Some(channel) = candidate(path)? {
            found.push(inspect(path, channel)?);
        }
    }
    found.sort_by_key(|d| d.channel);
    Ok(found)
}

fn candidate(path: &[u16]) -> io::Result<Option<Channel>> {
    let mut instance = [0u16; 256];
    let mut kind = 0;
    let mut bytes = size_of_val(&instance) as u32;
    // SAFETY: path viene de la lista MULTI_SZ y termina en NUL. CM usa bytes.
    unsafe {
        cm(CM_Get_Device_Interface_PropertyW(
            path.as_ptr(),
            &DEVPKEY_Device_InstanceId,
            &mut kind,
            instance.as_mut_ptr().cast(),
            &mut bytes,
            0,
        ))?;
    }
    let end = instance.iter().position(|c| *c == 0);
    let Some(end) = end.filter(|_| kind == DEVPROP_TYPE_STRING) else {
        return Err(io::Error::other("Identificador PnP inválido"));
    };
    let Some(channel) = Channel::from_instance(&String::from_utf16_lossy(&instance[..end])) else {
        return Ok(None);
    };

    let mut node = 0;
    let mut hardware = [0u16; 2048];
    bytes = size_of_val(&hardware) as u32;
    // SAFETY: instance tiene NUL. Un error de tamaño o una desconexión aborta.
    unsafe {
        cm(CM_Locate_DevNodeW(
            &mut node,
            instance.as_ptr(),
            CM_LOCATE_DEVNODE_NORMAL,
        ))?;
        cm(CM_Get_DevNode_PropertyW(
            node,
            &DEVPKEY_Device_HardwareIds,
            &mut kind,
            hardware.as_mut_ptr().cast(),
            &mut bytes,
            0,
        ))?;
    }
    let ids: Vec<_> = hardware
        .split(|c| *c == 0)
        .take_while(|s| !s.is_empty())
        .map(String::from_utf16_lossy)
        .collect();
    if kind != DEVPROP_TYPE_STRING_LIST || !channel.matches_usage(&ids) {
        return Err(io::Error::other(
            "Uso PnP inesperado. No se abrió esa colección.",
        ));
    }
    Ok(Some(channel))
}

struct Preparsed(PHIDP_PREPARSED_DATA);

impl Drop for Preparsed {
    fn drop(&mut self) {
        // SAFETY: existe un único propietario del recurso de HidD_GetPreparsedData.
        unsafe {
            HidD_FreePreparsedData(self.0);
        }
    }
}

impl Preparsed {
    fn reports(
        &self,
        kind: HIDP_REPORT_TYPE,
        bytes: u16,
        mut values: u16,
        mut buttons: u16,
    ) -> io::Result<Reports> {
        let mut ids = Vec::new();
        if values > 0 {
            let mut caps = vec![HIDP_VALUE_CAPS::default(); values.into()];
            // SAFETY: buffers dimensionados según HidP_GetCaps para este tipo.
            unsafe {
                hid(HidP_GetValueCaps(
                    kind,
                    caps.as_mut_ptr(),
                    &mut values,
                    self.0,
                ))?;
            }
            ids.extend(caps.iter().take(values.into()).map(|c| c.ReportID));
        }
        if buttons > 0 {
            let mut caps = vec![HIDP_BUTTON_CAPS::default(); buttons.into()];
            // SAFETY: mismo contrato que para los valores, con la cuenta de botones.
            unsafe {
                hid(HidP_GetButtonCaps(
                    kind,
                    caps.as_mut_ptr(),
                    &mut buttons,
                    self.0,
                ))?;
            }
            ids.extend(caps.iter().take(buttons.into()).map(|c| c.ReportID));
        }
        ids.sort_unstable();
        ids.dedup();
        Ok(Reports { bytes, ids })
    }
}

fn inspect(path: &[u16], channel: Channel) -> io::Result<Device> {
    // SAFETY: ruta PnP terminada en NUL. Acceso deseado = 0, uso compartido.
    let raw = unsafe {
        CreateFileW(
            path.as_ptr(),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            null(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        )
    };
    if raw == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: CreateFileW transfirió un handle válido que se cerrará al salir.
    let handle = unsafe { OwnedHandle::from_raw_handle(raw) };
    let mut data = 0;
    // SAFETY: handle vivo y puntero de salida válido.
    if !unsafe { HidD_GetPreparsedData(handle.as_raw_handle(), &mut data) } {
        return Err(io::Error::last_os_error());
    }
    let parsed = Preparsed(data);
    let mut c = HIDP_CAPS::default();
    // SAFETY: los datos siguen vivos durante todas las consultas al parser.
    unsafe {
        hid(HidP_GetCaps(parsed.0, &mut c))?;
    }
    let (_, page, usage) = channel.identity();
    if (c.UsagePage, c.Usage) != (page, usage) {
        return Err(io::Error::other("El descriptor HID no coincide con PnP"));
    }
    Ok(Device {
        channel,
        input: parsed.reports(
            HidP_Input,
            c.InputReportByteLength,
            c.NumberInputValueCaps,
            c.NumberInputButtonCaps,
        )?,
        output: parsed.reports(
            HidP_Output,
            c.OutputReportByteLength,
            c.NumberOutputValueCaps,
            c.NumberOutputButtonCaps,
        )?,
        feature: parsed.reports(
            HidP_Feature,
            c.FeatureReportByteLength,
            c.NumberFeatureValueCaps,
            c.NumberFeatureButtonCaps,
        )?,
    })
}
