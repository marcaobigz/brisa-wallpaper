mod displays;
mod media;
mod session;

use std::{error::Error, path::Path};
use windows::{
    Win32::{
        Foundation::*,
        Media::MediaFoundation::*,
        System::{Com::*, LibraryLoader::*},
        UI::WindowsAndMessaging::*,
    },
    core::{BOOL, implement, w},
};

const REPLAY: u32 = WM_APP + 1;
const FAILED: u32 = WM_APP + 2;

#[implement(IMFPMediaPlayerCallback)]
struct Events {
    control: usize,
    serial: usize,
}
impl IMFPMediaPlayerCallback_Impl for Events_Impl {
    fn OnMediaPlayerEvent(&self, header: *const MFP_EVENT_HEADER) {
        unsafe {
            if let Some(event) = header.as_ref() {
                let message = if event.hrEvent.is_err() {
                    FAILED
                } else if event.eEventType == MFP_EVENT_TYPE_PLAYBACK_ENDED {
                    REPLAY
                } else {
                    return;
                };
                let _ = PostMessageW(
                    Some(HWND(self.control as _)),
                    message,
                    WPARAM(self.serial),
                    LPARAM(event.hrEvent.0 as isize),
                );
            }
        }
    }
}

unsafe extern "system" fn find_host(top: HWND, data: LPARAM) -> BOOL {
    unsafe {
        if FindWindowExW(Some(top), None, w!("SHELLDLL_DefView"), None).is_ok() {
            if let Ok(host) = FindWindowExW(None, Some(top), w!("WorkerW"), None) {
                *(data.0 as *mut Option<HWND>) = Some(host);
                return false.into();
            }
        }
    }
    true.into()
}

fn desktop_host() -> Result<HWND, Box<dyn Error>> {
    unsafe {
        let shell = FindWindowW(w!("Progman"), None)?;
        // Explorer creates the layer behind desktop icons on supported shell layouts.
        SendMessageTimeoutW(
            shell,
            0x052c,
            WPARAM(0xd),
            LPARAM(1),
            SMTO_ABORTIFHUNG,
            1000,
            None,
        );
        let mut host: Option<HWND> = None;
        let _ = EnumWindows(Some(find_host), LPARAM(&mut host as *mut _ as isize));
        if let Some(host) = host {
            return Ok(host);
        }
        // Newer Explorer layouts keep WorkerW inside Progman.
        if FindWindowExW(Some(shell), None, w!("SHELLDLL_DefView"), None).is_ok() {
            if let Ok(host) = FindWindowExW(Some(shell), None, w!("WorkerW"), None) {
                return Ok(host);
            }
        }
        Err("O Explorer não disponibilizou uma camada de wallpaper compatível.".into())
    }
}

struct Window(HWND);
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args_os().skip(1);
    let first = args
        .next()
        .ok_or("Uso: brisa-wallpaper [--check] arquivo.mp4")?;
    let check = first == "--check";
    let path = if check {
        args.next().ok_or("Informe o arquivo MP4.")?
    } else {
        first
    };
    if args.next().is_some() {
        return Err("Informe apenas um arquivo MP4.".into());
    }
    let (_file, name) = media::open_local(Path::new(&path))?;
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let result = (|| -> Result<(), Box<dyn Error>> {
            MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
            let result = match media::validate_video(&name) {
                Ok(true) if check => {
                    println!("MP4/H.264 compatível.");
                    Ok(())
                }
                Ok(true) => session::play(&name),
                Ok(false) => {
                    Err("Vídeo incompatível. Use H.264 com até 8192 pixels por dimensão.".into())
                }
                Err(error) => Err(error.into()),
            };
            MFShutdown()?;
            result
        })();
        CoUninitialize();
        result
    }
}

fn main() {
    if let Err(error) = run() {
        eprintln!("Brisa: {error}");
        std::process::exit(1);
    }
}
