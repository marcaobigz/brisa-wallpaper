use super::*;
use crate::displays::{self, Display};
use std::collections::{HashMap, HashSet};
use windows::{Win32::Graphics::Gdi::ScreenToClient, core::HSTRING};

const REFRESH: u32 = WM_APP + 3;
const SUSPEND: u32 = WM_APP + 4;
const TOGGLE: u32 = WM_APP + 5;

pub unsafe extern "system" fn control_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    unsafe {
        let signal = match msg {
            WM_CLOSE => {
                PostQuitMessage(0);
                return LRESULT(0);
            }
            WM_DISPLAYCHANGE => REFRESH,
            WM_POWERBROADCAST if wp.0 == 4 => SUSPEND,
            WM_POWERBROADCAST if matches!(wp.0, 6 | 7 | 18) => REFRESH,
            WM_COMMAND => TOGGLE,
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        };
        let _ = PostMessageW(Some(hwnd), signal, wp, lp);
        LRESULT(1)
    }
}

struct Renderer {
    player: IMFPMediaPlayer,
    surface: Window,
    serial: usize,
    paused: bool,
}
impl Drop for Renderer {
    fn drop(&mut self) {
        unsafe {
            let _ = self.player.Shutdown();
        }
    }
}
impl Renderer {
    unsafe fn new(
        path: &HSTRING,
        control: HWND,
        host: HWND,
        display: &Display,
        serial: usize,
    ) -> Result<Self, Box<dyn Error>> {
        unsafe {
            let r = display.rect;
            let mut origin = POINT {
                x: r.left,
                y: r.top,
            };
            ScreenToClient(host, &mut origin).ok()?;
            let surface = Window(CreateWindowExW(
                WS_EX_NOACTIVATE,
                w!("STATIC"),
                None,
                WS_CHILD | WS_VISIBLE,
                origin.x,
                origin.y,
                r.right - r.left,
                r.bottom - r.top,
                Some(host),
                None,
                None,
                None,
            )?);
            let callback: IMFPMediaPlayerCallback = Events {
                control: control.0 as usize,
                serial,
            }
            .into();
            let mut player = None;
            MFPCreateMediaPlayer(
                path,
                false,
                MFP_CREATION_OPTIONS(0),
                &callback,
                Some(surface.0),
                Some(&mut player),
            )?;
            let renderer = Self {
                player: player.ok_or("Falha ao criar player")?,
                surface,
                serial,
                paused: true,
            };
            renderer.player.SetMute(true)?;
            Ok(renderer)
        }
    }
    fn pause(&mut self, paused: bool) -> windows::core::Result<()> {
        if paused != self.paused {
            unsafe {
                if paused {
                    self.player.Pause()?
                } else {
                    self.player.Play()?
                }
            }
            self.paused = paused;
        }
        Ok(())
    }
}

pub fn play(path: &HSTRING) -> Result<(), Box<dyn Error>> {
    unsafe {
        let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
            windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        );
        let module = GetModuleHandleW(None)?;
        let class = w!("BrisaWallpaperWindow");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(control_proc),
            hInstance: module.into(),
            lpszClassName: class,
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return Err(windows::core::Error::from_thread().into());
        }
        let menu = CreateMenu()?;
        let control = Window(CreateWindowExW(
            Default::default(),
            class,
            w!("Brisa — clique na tela para pausar ou retomar"),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            520,
            100,
            None,
            Some(menu),
            Some(module.into()),
            None,
        )?);
        let mut known = Vec::<Display>::new();
        let mut manual = HashSet::new();
        let mut renderers = HashMap::<String, Renderer>::new();
        let mut serial = 0;
        let mut suspended = false;
        let mut dirty = true;
        if SetTimer(Some(control.0), 1, 1000, None) == 0 {
            return Err(windows::core::Error::from_thread().into());
        }
        loop {
            if !suspended {
                if let Ok(current) = displays::connected() {
                    if dirty || known != current {
                        renderers.retain(|id, _| {
                            !dirty && current.iter().any(|d| &d.id == id && known.contains(d))
                        });
                        while GetMenuItemCount(Some(menu)) > 0 {
                            RemoveMenu(menu, 0, MF_BYPOSITION)?;
                        }
                        for (i, d) in current.iter().enumerate() {
                            AppendMenuW(
                                menu,
                                MF_STRING,
                                i + 1,
                                &HSTRING::from(d.name.trim_start_matches(r"\\.\")),
                            )?;
                        }
                        known = current;
                        dirty = false;
                        DrawMenuBar(control.0)?;
                    }
                    let windows = displays::covering_windows();
                    for (i, d) in known.iter().enumerate() {
                        let paused = manual.contains(&d.id)
                            || windows.iter().any(|&(r, max)| {
                                displays::covers(r, d.rect) || max && displays::covers(r, d.work)
                            });
                        let flags = if paused { MF_CHECKED } else { MF_UNCHECKED };
                        CheckMenuItem(menu, (i + 1) as u32, flags.0);
                        if renderers
                            .get(&d.id)
                            .is_some_and(|v| !IsWindow(Some(v.surface.0)).as_bool())
                        {
                            renderers.remove(&d.id);
                        }
                        if !renderers.contains_key(&d.id) {
                            serial += 1;
                            match desktop_host()
                                .and_then(|host| Renderer::new(path, control.0, host, d, serial))
                            {
                                Ok(v) => {
                                    renderers.insert(d.id.clone(), v);
                                }
                                Err(e) => {
                                    eprintln!("{}: {e}", d.name);
                                    continue;
                                }
                            }
                        }
                        if let Some(v) = renderers.get_mut(&d.id) {
                            if let Err(e) = v.pause(paused) {
                                eprintln!("{}: {e}", d.name);
                                renderers.remove(&d.id);
                            }
                        }
                    }
                }
            }
            // Dispatch ordinary window traffic without re-enumerating monitors.
            loop {
                let mut msg = MSG::default();
                match GetMessageW(&mut msg, None, 0, 0).0 {
                    -1 => return Err(windows::core::Error::from_thread().into()),
                    0 => return Ok(()),
                    _ => {}
                }
                if msg.hwnd == control.0 {
                    match msg.message {
                        WM_TIMER => break,
                        REFRESH => {
                            dirty = true;
                            suspended = false;
                            break;
                        }
                        SUSPEND => {
                            suspended = true;
                            renderers.clear();
                            break;
                        }
                        TOGGLE => {
                            if let Some(d) = msg.wParam.0.checked_sub(1).and_then(|i| known.get(i))
                            {
                                if !manual.remove(&d.id) {
                                    manual.insert(d.id.clone());
                                }
                            }
                            break;
                        }
                        REPLAY | FAILED => {
                            if let Some((id, v)) =
                                renderers.iter().find(|(_, v)| v.serial == msg.wParam.0)
                            {
                                if msg.message == FAILED || (!v.paused && v.player.Play().is_err())
                                {
                                    let key = id.clone();
                                    renderers.remove(&key);
                                }
                            }
                            continue;
                        }
                        _ => {}
                    }
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}
