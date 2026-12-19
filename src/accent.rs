use crate::settings;
use std::error::Error;
use windows::{
    Win32::System::LibraryLoader::*,
    core::{PCSTR, w},
};

#[repr(C)]
#[derive(Clone, Copy)]
struct Preference {
    start: u32,
    accent: u32,
}
type Get = unsafe extern "system" fn(*mut Preference, bool) -> i32;
type Set = unsafe extern "system" fn(*const Preference, bool) -> i32;

fn functions() -> Result<(Get, Set), Box<dyn Error>> {
    unsafe {
        let library =
            GetModuleHandleW(w!("uxtheme.dll")).or_else(|_| LoadLibraryW(w!("uxtheme.dll")))?;
        let get = GetProcAddress(library, PCSTR(120usize as *const u8))
            .ok_or("Leitura da cor indisponível neste Windows.")?;
        let set = GetProcAddress(library, PCSTR(122usize as *const u8))
            .ok_or("Alteração da cor indisponível neste Windows.")?;
        Ok((
            std::mem::transmute::<unsafe extern "system" fn() -> isize, Get>(get),
            std::mem::transmute::<unsafe extern "system" fn() -> isize, Set>(set),
        ))
    }
}

fn get_color(get: Get) -> Result<Preference, Box<dyn Error>> {
    let mut value = Preference {
        start: 0,
        accent: 0,
    };
    let result = unsafe { get(&mut value, true) };
    if result < 0 {
        return Err(format!("Falha ao ler a cor do Windows: 0x{:08X}", result as u32).into());
    }
    Ok(value)
}

fn set_color(set: Set, preference: &Preference) -> Result<(), Box<dyn Error>> {
    let result = unsafe { set(preference, true) };
    if result < 0 {
        return Err(format!("Falha ao alterar a cor do Windows: 0x{:08X}", result as u32).into());
    }
    Ok(())
}

pub fn apply(rgb: [u8; 3]) -> Result<(), Box<dyn Error>> {
    let (get, set) = functions()?;
    let mut current = get_color(get)?;
    if settings::saved_color()?.is_none() {
        settings::save_color(&format!("{},{}", current.start, current.accent))?;
    }
    current.accent = u32::from(rgb[0]) | (u32::from(rgb[1]) << 8) | (u32::from(rgb[2]) << 16);
    set_color(set, &current)
}

pub fn restore() -> Result<(), Box<dyn Error>> {
    let saved = settings::saved_color()?.ok_or("Não há uma cor anterior salva pelo WallbZ.")?;
    let value = saved.to_str().ok_or("Registro de cor anterior inválido.")?;
    let (start, accent) = value
        .split_once(',')
        .ok_or("Registro de cor anterior inválido.")?;
    let previous = Preference {
        start: start.parse()?,
        accent: accent.parse()?,
    };
    let (_, set) = functions()?;
    set_color(set, &previous)?;
    settings::clear_color()?;
    Ok(())
}
