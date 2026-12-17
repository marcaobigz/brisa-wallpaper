mod media;

use std::{error::Error, path::Path};
use windows::{
    Win32::{Foundation::*, Media::MediaFoundation::*, System::{Com::*, LibraryLoader::*}, UI::WindowsAndMessaging::*},
    core::{implement, w, BOOL},
};

const REPLAY: u32 = WM_APP + 1;
const FAILED: u32 = WM_APP + 2;

#[implement(IMFPMediaPlayerCallback)]
struct Events(usize);
impl IMFPMediaPlayerCallback_Impl for Events_Impl {
    fn OnMediaPlayerEvent(&self, header: *const MFP_EVENT_HEADER) {
        unsafe {
            if let Some(event) = header.as_ref() {
                let message = if event.hrEvent.is_err() { FAILED }
                    else if event.eEventType == MFP_EVENT_TYPE_PLAYBACK_ENDED { REPLAY }
                    else { return };
                let _ = PostMessageW(Some(HWND(self.0 as _)), message, WPARAM(0), LPARAM(event.hrEvent.0 as isize));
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
        SendMessageTimeoutW(shell, 0x052c, WPARAM(0xd), LPARAM(1), SMTO_ABORTIFHUNG, 1000, None);
        let mut host: Option<HWND> = None;
        let _ = EnumWindows(Some(find_host), LPARAM(&mut host as *mut _ as isize));
        if let Some(host) = host { return Ok(host); }
        // Newer Explorer layouts keep WorkerW inside Progman.
        if FindWindowExW(Some(shell), None, w!("SHELLDLL_DefView"), None).is_ok() {
            if let Ok(host) = FindWindowExW(Some(shell), None, w!("WorkerW"), None) { return Ok(host); }
        }
        Err("O Explorer não disponibilizou uma camada de wallpaper compatível.".into())
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if msg == WM_DESTROY { PostQuitMessage(0); }
        DefWindowProcW(hwnd, msg, wp, lp)
    }
}

struct Window(HWND);
impl Drop for Window {
    fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.0); } }
}

fn play(path: &windows::core::HSTRING) -> Result<(), Box<dyn Error>> {
    unsafe {
        let host = desktop_host()?;
        let module = GetModuleHandleW(None)?;
        let class = w!("BrisaWallpaperWindow");
        let wc = WNDCLASSW { lpfnWndProc: Some(window_proc), hInstance: module.into(), lpszClassName: class, ..Default::default() };
        if RegisterClassW(&wc) == 0 { return Err(windows::core::Error::from_thread().into()); }
        let control = Window(CreateWindowExW(Default::default(), class, w!("Brisa Wallpaper — Feche para encerrar"), WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_VISIBLE, CW_USEDEFAULT, CW_USEDEFAULT, 400, 80, None, None, Some(module.into()), None)?);
        let mut bounds = RECT::default();
        GetClientRect(host, &mut bounds)?;
        let surface = Window(CreateWindowExW(WS_EX_NOACTIVATE, class, None, WS_CHILD | WS_VISIBLE, 0, 0, bounds.right, bounds.bottom, Some(host), None, Some(module.into()), None)?);
        let callback: IMFPMediaPlayerCallback = Events(control.0.0 as usize).into();
        let mut player = None;
        MFPCreateMediaPlayer(path, false, MFP_CREATION_OPTIONS(0), &callback, Some(surface.0), Some(&mut player))?;
        let player = player.ok_or("Falha ao criar o player.")?;
        let result = (|| -> Result<(), Box<dyn Error>> {
            player.SetMute(true)?;
            player.Play()?;
            let mut msg = MSG::default();
            loop {
                match GetMessageW(&mut msg, None, 0, 0).0 {
                    -1 => return Err(windows::core::Error::from_thread().into()),
                    0 => break,
                    _ if msg.hwnd == control.0 && msg.message == REPLAY => player.Play()?,
                    _ if msg.hwnd == control.0 && msg.message == FAILED => return Err(format!("Erro de reprodução 0x{:08X}", msg.lParam.0 as u32).into()),
                    _ => { let _ = TranslateMessage(&msg); DispatchMessageW(&msg); }
                }
            }
            Ok(())
        })();
        player.Shutdown()?;
        result
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args_os().skip(1);
    let first = args.next().ok_or("Uso: brisa-wallpaper [--check] arquivo.mp4")?;
    let check = first == "--check";
    let path = if check { args.next().ok_or("Informe o arquivo MP4.")? } else { first };
    if args.next().is_some() { return Err("Informe apenas um arquivo MP4.".into()); }
    let (_file, name) = media::open_local(Path::new(&path))?;
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let result = (|| -> Result<(), Box<dyn Error>> {
            MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
            let result = match media::validate_video(&name) {
                Ok(true) if check => { println!("MP4/H.264 compatível."); Ok(()) },
                Ok(true) => play(&name),
                Ok(false) => Err("Vídeo incompatível. Use H.264 com até 8192 pixels por dimensão.".into()),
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
