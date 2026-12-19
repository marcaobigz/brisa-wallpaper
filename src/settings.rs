use std::{ffi::OsString, os::windows::ffi::OsStringExt, path::PathBuf};
use windows::{
    Win32::{Foundation::*, System::Registry::*},
    core::{HSTRING, Result},
};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const MEDIA: &str = r"Software\BrisaWallpaper\Wallpapers";
const PAUSE: &str = r"Software\BrisaWallpaper\ManualPause";
const SPEED: &str = r"Software\BrisaWallpaper\Speed";
const FRAME: &str = r"Software\BrisaWallpaper\Frame";
const POSITION: &str = r"Software\BrisaWallpaper\Position";
const COLOR_STATE: &str = r"Software\BrisaWallpaper\Color";

fn read(key: &str, name: &str) -> Result<Option<OsString>> {
    let key = HSTRING::from(key);
    let name = HSTRING::from(name);
    let mut bytes = 0;
    unsafe {
        let status = RegGetValueW(
            HKEY_CURRENT_USER,
            &key,
            &name,
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut bytes),
        );
        if status == ERROR_FILE_NOT_FOUND || status == ERROR_PATH_NOT_FOUND {
            return Ok(None);
        }
        status.ok()?;
        let mut units = vec![0u16; bytes.div_ceil(2) as usize];
        RegGetValueW(
            HKEY_CURRENT_USER,
            &key,
            &name,
            RRF_RT_REG_SZ,
            None,
            Some(units.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
        .ok()?;
        Ok(Some(OsString::from_wide(
            &units[..(bytes as usize / 2).saturating_sub(1)],
        )))
    }
}

fn write(key: &str, name: &str, value: &HSTRING) -> Result<()> {
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(key),
            &HSTRING::from(name),
            REG_SZ.0,
            Some(value.as_ptr().cast()),
            ((value.len() + 1) * 2) as u32,
        )
        .ok()
    }
}
pub fn saved_color() -> Result<Option<OsString>> {
    read(COLOR_STATE, "Previous")
}
pub fn save_color(value: &str) -> Result<()> {
    write(COLOR_STATE, "Previous", &HSTRING::from(value))
}
pub fn clear_color() -> Result<()> {
    let result = unsafe {
        RegDeleteKeyValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(COLOR_STATE),
            &HSTRING::from("Previous"),
        )
    };
    if result == ERROR_FILE_NOT_FOUND || result == ERROR_PATH_NOT_FOUND {
        Ok(())
    } else {
        result.ok()
    }
}
pub fn automatic_color() -> Result<bool> {
    Ok(read(COLOR_STATE, "Automatic")?.is_some_and(|v| v == "1"))
}
pub fn set_automatic_color(enabled: bool) -> Result<()> {
    write(
        COLOR_STATE,
        "Automatic",
        &HSTRING::from(if enabled { "1" } else { "0" }),
    )
}

pub fn wallpaper(id: &str) -> Result<Option<PathBuf>> {
    Ok(read(MEDIA, id)?.map(PathBuf::from))
}
pub fn save_wallpaper(id: &str, path: &HSTRING) -> Result<()> {
    write(MEDIA, id, path)
}
pub fn paused(id: &str) -> Result<bool> {
    Ok(read(PAUSE, id)?.is_some_and(|s| s == "1"))
}
pub fn save_pause(id: &str, value: bool) -> Result<()> {
    write(PAUSE, id, &HSTRING::from(if value { "1" } else { "0" }))
}
pub fn speed(id: &str) -> Result<f32> {
    Ok(match read(SPEED, id)?.as_deref().and_then(|v| v.to_str()) {
        Some("0.5") => 0.5,
        Some("1.5") => 1.5,
        _ => 1.0,
    })
}
pub fn save_speed(id: &str, speed: f32) -> Result<()> {
    write(SPEED, id, &HSTRING::from(speed.to_string()))
}
pub fn frame(id: &str) -> Result<u32> {
    Ok(match read(FRAME, id)?.as_deref().and_then(|v| v.to_str()) {
        Some("fill") => 0,
        Some("stretch") => 2,
        _ => 1,
    })
}
pub fn save_frame(id: &str, value: u32) -> Result<()> {
    write(
        FRAME,
        id,
        &HSTRING::from(match value {
            0 => "fill",
            2 => "stretch",
            _ => "fit",
        }),
    )
}
pub fn position(id: &str) -> Result<u32> {
    Ok(read(POSITION, id)?
        .and_then(|s| s.to_str().and_then(|v| v.parse::<u32>().ok()))
        .filter(|v| *v <= 8)
        .unwrap_or(4))
}
pub fn save_position(id: &str, value: u32) -> Result<()> {
    write(POSITION, id, &HSTRING::from(value.min(8).to_string()))
}
pub fn registered() -> Result<bool> {
    Ok(read(RUN, "BrisaWallpaper")?.is_some())
}
pub fn set_startup(enable: bool) -> std::result::Result<(), Box<dyn std::error::Error>> {
    if enable {
        let exe = std::env::current_exe()?;
        let mut command = OsString::from("\"");
        command.push(exe);
        command.push("\" --startup");
        let value = HSTRING::from(command.as_os_str());
        if value.len() >= 260 {
            return Err(
                "Mova o executável para um caminho mais curto antes de ativar a inicialização."
                    .into(),
            );
        }
        write(RUN, "BrisaWallpaper", &value)?;
    } else {
        let status = unsafe {
            RegDeleteKeyValueW(
                HKEY_CURRENT_USER,
                &HSTRING::from(RUN),
                &HSTRING::from("BrisaWallpaper"),
            )
        };
        if status != ERROR_FILE_NOT_FOUND && status != ERROR_PATH_NOT_FOUND {
            status.ok()?;
        }
    }
    Ok(())
}
