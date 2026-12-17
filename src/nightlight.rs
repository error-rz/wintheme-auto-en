///Windows Night Mode (Night Light) control.
///
///Directly manipulate CloudStore registry binary data:
///-byte 18: 0x15 = on, 0x13 = off
///-Total length when enabled is 43 bytes (bytes 23-24 = 0x10 0x00)
///-total length 41 bytes when closed
///-bytes 10-14: self-increasing counter, +1 for each change

use anyhow::{anyhow, Result};
use winreg::enums::*;
use winreg::{RegKey, RegValue};

const REG_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\CloudStore\Store\DefaultAccount\Current\default$windows.data.bluelightreduction.bluelightreductionstate\windows.data.bluelightreduction.bluelightreductionstate";

fn open_key(writable: bool) -> Result<RegKey> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let flags = if writable { KEY_READ | KEY_WRITE } else { KEY_READ };
    hkcu.open_subkey_with_flags(REG_PATH, flags)
        .map_err(|e| anyhow!("Can't open Night Light Registry key: {e}"))
}

pub fn is_enabled() -> Result<bool> {
    let key = open_key(false)?;
    let data = key.get_raw_value("Data")?;
    Ok(data.bytes.get(18) == Some(&0x15))
}

pub fn set_enabled(enable: bool) -> Result<()> {
    let key = open_key(true)?;
    let old = key.get_raw_value("Data")?.bytes;

    let currently = old.get(18) == Some(&0x15);
    if currently == enable {
        return Ok(());
    }

    let new_data: Vec<u8> = if currently {
        // On -> Off: 43 -> 41 bytes
        if old.len() < 43 {
            return Err(anyhow!("Registry data length abnormality ({}), abandon the modification", old.len()));
        }
        let mut d = vec![0u8; 41];
        d[0..22].copy_from_slice(&old[0..22]);
        d[23..41].copy_from_slice(&old[25..43]);
        d[18] = 0x13;
        d
    } else {
        // Off -> On: 41 -> 43 bytes
        if old.len() < 41 {
            return Err(anyhow!("Registry data length abnormality ({}), abandon the modification", old.len()));
        }
        let mut d = vec![0u8; 43];
        d[0..22].copy_from_slice(&old[0..22]);
        d[25..43].copy_from_slice(&old[23..41]);
        d[18] = 0x15;
        d[23] = 0x10;
        d[24] = 0x00;
        d
    };

    let mut final_data = new_data;
    // Counter that increments from 10 to 14 bytes
    for i in 10..15 {
        if final_data[i] != 0xFF {
            final_data[i] += 1;
            break;
        }
    }

    key.set_raw_value(
        "Data",
        &RegValue {
            bytes: final_data,
            vtype: REG_BINARY,
        },
    )?;
    crate::log(&format!("Night mode is{}", if enturn onle { "turn on" } else { "closure" }));
    Ok(())
}

pub fn toggle() -> Result<bool> {
    let enabled = is_enabled()?;
    set_enabled(!enabled)?;
    Ok(!enabled)
}