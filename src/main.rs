#![windows_subsystem = "windows"]
mod accent;
mod displays;
mod interface;
mod media;
mod session;
mod settings;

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
const TRANSPORT_EVENT: u32 = WM_APP + 10;
const FAILED: u32 = WM_APP + 2;

#[implement(IMFPMediaPlayerCallback)]
struct Events {
    control: usize,
    serial: usize,
    stretch: bool,
}
impl IMFPMediaPlayerCallback_Impl for Events_Impl {
    fn OnMediaPlayerEvent(&self, header: *const MFP_EVENT_HEADER) {
        unsafe {
            if let Some(event) = header.as_ref() {
                if event.eEventType == MFP_EVENT_TYPE_PLAY && event.hrEvent.is_ok() && self.stretch
                {
                    if let Some(player) = event.pMediaPlayer.as_ref() {
                        let _ = player.SetAspectRatioMode(MFVideoARMode_None.0 as u32);
                    }
                }
                let message = if event.hrEvent.is_err() {
                    FAILED
                } else if event.eEventType == MFP_EVENT_TYPE_PLAYBACK_ENDED {
                    REPLAY
                } else if matches!(
                    event.eEventType,
                    MFP_EVENT_TYPE_PLAY | MFP_EVENT_TYPE_PAUSE | MFP_EVENT_TYPE_POSITION_SET
                ) {
                    TRANSPORT_EVENT
                } else {
                    return;
                };
                let _ = PostMessageW(
                    Some(HWND(self.control as _)),
                    message,
                    WPARAM(self.serial),
                    LPARAM(if message == TRANSPORT_EVENT {
                        event.eEventType.0 as isize
                    } else {
                        event.hrEvent.0 as isize
                    }),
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

struct MediaRuntime;
impl MediaRuntime {
    fn start() -> windows::core::Result<Self> {
        unsafe {
            MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
        }
        Ok(Self)
    }
}
impl Drop for MediaRuntime {
    fn drop(&mut self) {
        unsafe {
            let _ = MFShutdown();
        }
    }
}

fn validated(path: &Path) -> Result<(std::fs::File, windows::core::HSTRING), Box<dyn Error>> {
    let (file, name) = media::open_local(path)?;
    if !media::validate_video(&name)? {
        return Err("Use um MP4/H.264 de até 8192 pixels por dimensão.".into());
    }
    Ok((file, name))
}
struct Instance(HANDLE);
impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let startup = matches!(&args[..],[s] if s=="--startup");
    let color_check = matches!(&args[..], [s, _] if s == "--sample-color");
    if !startup {
        unsafe {
            use windows::Win32::System::Console::*;
            let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
    let (path,target,check)=match &args[..] {
        [] => (None,None,false),
        [s] if s=="--startup" || s=="--restore" => (None,None,false),
        [s,value] if s=="--autostart" => {return match value.to_str() {
            Some("on")=>settings::set_startup(true),Some("off")=>settings::set_startup(false),
            _=>Err("Use --autostart on ou off.".into()) };},
        [s,p] if s=="--check" || s=="--sample-color" => (Some(Path::new(p)),None,true),
        [s,monitor,p] if s=="--monitor"=>(Some(Path::new(p)),Some(monitor.to_string_lossy().into_owned()),false),
        [p] => (Some(Path::new(p)),None,false),
        _=>return Err("Uso: brisa-wallpaper [arquivo.mp4 | --monitor DISPLAY1 arquivo.mp4 | --restore | --autostart on/off]".into())
    };
    let _instance = if check {
        None
    } else {
        let handle = unsafe {
            windows::Win32::System::Threading::CreateMutexW(
                None,
                false,
                w!("Local\\BrisaWallpaper.Player"),
            )?
        };
        let exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        let guard = Instance(handle);
        if exists {
            if startup {
                return Ok(());
            }
            if path.is_none() {
                if let Ok(hwnd) = unsafe { FindWindowW(w!("BrisaWallpaperWindow"), None) } {
                    unsafe {
                        let _ = ShowWindow(hwnd, SW_RESTORE);
                        let _ = SetForegroundWindow(hwnd);
                    }
                    return Ok(());
                }
            }
            return Err("Feche o WallbZ em execução antes de abrir outro perfil.".into());
        }
        Some(guard)
    };
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
    }
    let result = (|| {
        let runtime = path.map(|_| MediaRuntime::start()).transpose()?;
        let imported = path.map(validated).transpose()?;
        if check {
            if color_check {
                let rgb = media::sample_color(&imported.as_ref().unwrap().1)?;
                println!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]);
            } else {
                println!("MP4/H.264 compatível.");
            }
            return Ok(());
        }
        if let Some((_, name)) = &imported {
            let screens = displays::connected()?;
            if let Some(target) = target {
                let screen = screens
                    .iter()
                    .find(|d| {
                        d.name
                            .trim_start_matches(r"\\.\")
                            .eq_ignore_ascii_case(&target)
                    })
                    .ok_or("Monitor não encontrado. Use o nome mostrado no menu do WallbZ.")?;
                settings::save_wallpaper(&screen.id, name)?;
            } else {
                settings::save_wallpaper("", name)?;
                for d in screens {
                    settings::save_wallpaper(&d.id, name)?;
                }
            }
        }
        session::play(runtime, startup)
    })();
    unsafe {
        CoUninitialize();
    }
    result
}
fn main() {
    if let Err(error) = run() {
        eprintln!("WallbZ: {error}");
        std::process::exit(1);
    }
}
