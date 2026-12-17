use std::{ffi::OsString, os::windows::ffi::OsStringExt, path::PathBuf};
use windows::{
    Win32::{Foundation::*, System::Registry::*},
    core::{HSTRING, Result},
};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const MEDIA: &str = r"Software\BrisaWallpaper\Wallpapers";
const PAUSE: &str = r"Software\BrisaWallpaper\ManualPause";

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
