use super::*;
use crate::displays::{self, Display};
use std::{
    collections::HashMap,
    path::PathBuf,
    time::{Duration, Instant},
};
use windows::{Win32::Graphics::Gdi::ScreenToClient, core::HSTRING};

use crate::interface as ui;
const CLOSE: u32 = WM_APP + 7;
const TRAY_EVENT: u32 = WM_APP + 8;
const READD: u32 = WM_APP + 9;
fn taskbar_created() -> u32 {
    static MSG: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *MSG.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}
const AUTOSTART: usize = 0x7000;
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
            WM_CLOSE => CLOSE,
            ui::TRAY => TRAY_EVENT,
            m if m != 0 && m == taskbar_created() => READD,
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
    covered_since: Option<Instant>,
    player: IMFPMediaPlayer,
    surface: Window,
    _media: std::fs::File,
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
        path: &std::path::Path,
        control: HWND,
        host: HWND,
        display: &Display,
        serial: usize,
    ) -> Result<Self, Box<dyn Error>> {
        unsafe {
            let (file, name) = validated(path)?;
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
                &name,
                false,
                MFP_CREATION_OPTIONS(0),
                &callback,
                Some(surface.0),
                Some(&mut player),
            )?;
            let renderer = Self {
                covered_since: None,
                player: player.ok_or("Falha ao criar player")?,
                surface,
                _media: file,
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

pub fn play(mut runtime: Option<MediaRuntime>, startup: bool) -> Result<(), Box<dyn Error>> {
    unsafe {
        let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
            windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        );
        let module = GetModuleHandleW(None)?;
        let class = w!("BrisaWallpaperWindow");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(control_proc),
            hbrBackground: windows::Win32::Graphics::Gdi::GetSysColorBrush(
                windows::Win32::Graphics::Gdi::COLOR_BTNFACE,
            ),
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
            w!("Brisa Wallpaper"),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            520,
            220,
            None,
            Some(menu),
            Some(module.into()),
            None,
        )?);
        let panel = ui::Panel::new(control.0)?;
        let mut tray = ui::Tray::new(control.0)?;
        let mut known = Vec::<Display>::new();
        let _ = ShowWindow(
            control.0,
            if startup && tray.active {
                SW_HIDE
            } else {
                SW_SHOW
            },
        );
        let mut profiles = HashMap::<String, (Option<PathBuf>, bool)>::new();
        let mut retry = HashMap::<String, Instant>::new();
        let mut renderers = HashMap::<String, Renderer>::new();
        let mut serial = 0;
        let mut suspended = false;
        let mut last_status = None;
        let mut dirty = true;
        let mut startup_wait = startup;
        if SetTimer(Some(control.0), 1, 1000, None) == 0 {
            return Err(windows::core::Error::from_thread().into());
        }
        loop {
            if !suspended && !startup_wait {
                if let Ok(current) = displays::connected() {
                    if dirty || known != current {
                        renderers.retain(|id, _| {
                            !dirty && current.iter().any(|d| &d.id == id && known.contains(d))
                        });
                        while GetMenuItemCount(Some(menu)) > 0 {
                            RemoveMenu(menu, 0, MF_BYPOSITION)?;
                        }
                        let fallback = settings::wallpaper("")?;
                        for d in &current {
                            if !profiles.contains_key(&d.id) {
                                profiles.insert(
                                    d.id.clone(),
                                    (
                                        settings::wallpaper(&d.id)?.or_else(|| fallback.clone()),
                                        settings::paused(&d.id)?,
                                    ),
                                );
                            }
                        }
                        AppendMenuW(menu, MF_STRING, AUTOSTART, w!("Iniciar com o Windows"))?;
                        CheckMenuItem(
                            menu,
                            AUTOSTART as u32,
                            if settings::registered()? {
                                MF_CHECKED.0
                            } else {
                                MF_UNCHECKED.0
                            },
                        );
                        AppendMenuW(menu, MF_STRING, ui::EXIT, w!("Sair"))?;
                        let selected = panel
                            .selected()
                            .and_then(|i| known.get(i))
                            .and_then(|old| current.iter().position(|d| d.id == old.id))
                            .unwrap_or(0);
                        panel.populate(&current, selected);
                        panel.show(current.get(selected).and_then(|d| profiles.get(&d.id)));
                        known = current;
                        dirty = false;
                        DrawMenuBar(control.0)?;
                    }
                    let windows = displays::covering_windows();
                    for d in &known {
                        let (path, manual) = &profiles[&d.id];
                        let paused = *manual
                            || windows.iter().any(|&(r, max)| {
                                displays::covers(r, d.rect) || max && displays::covers(r, d.work)
                            });

                        if renderers
                            .get(&d.id)
                            .is_some_and(|v| !IsWindow(Some(v.surface.0)).as_bool())
                        {
                            renderers.remove(&d.id);
                        }
                        if !renderers.contains_key(&d.id) {
                            let Some(path) = path else { continue };
                            if paused || retry.get(&d.id).is_some_and(|t| Instant::now() < *t) {
                                continue;
                            }
                            if runtime.is_none() {
                                runtime = Some(MediaRuntime::start()?);
                            }
                            serial += 1;
                            match desktop_host()
                                .and_then(|host| Renderer::new(path, control.0, host, d, serial))
                            {
                                Ok(v) => {
                                    renderers.insert(d.id.clone(), v);
                                }
                                Err(e) => {
                                    retry.insert(
                                        d.id.clone(),
                                        Instant::now() + Duration::from_secs(30),
                                    );
                                    eprintln!("{}: {e}", d.name);
                                    continue;
                                }
                            }
                        }
                        if let Some(v) = renderers.get_mut(&d.id) {
                            // A manual pause keeps the chosen frame visible on the desktop.
                            if paused && !manual {
                                let since = v.covered_since.get_or_insert_with(Instant::now);
                                if since.elapsed() >= Duration::from_secs(120) {
                                    renderers.remove(&d.id);
                                    continue;
                                }
                            } else {
                                v.covered_since = None;
                            }
                            if let Err(e) = v.pause(paused) {
                                eprintln!("{}: {e}", d.name);
                                renderers.remove(&d.id);
                            }
                        }
                    }
                    let status = panel.selected().and_then(|i| known.get(i)).map_or("", |d| {
                        let (path, manual) = &profiles[&d.id];
                        if path.is_none() {
                            ""
                        } else if *manual {
                            "Pausado manualmente"
                        } else if windows.iter().any(|&(r, max)| {
                            displays::covers(r, d.rect) || max && displays::covers(r, d.work)
                        }) {
                            "Pausado enquanto outra janela cobre este monitor"
                        } else if let Some(renderer) = renderers.get(&d.id) {
                            match renderer.player.GetState() {
                                Ok(MFP_MEDIAPLAYER_STATE_PLAYING) => "Reproduzindo",
                                Ok(_) => "Iniciando reprodução",
                                Err(_) => "Estado do player indisponível",
                            }
                        } else {
                            "Aguardando reprodução"
                        }
                    });
                    if last_status != Some(status) {
                        panel.status(status);
                        last_status = Some(status);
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
                        WM_TIMER => {
                            startup_wait = false;
                            break;
                        }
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
                        CLOSE => {
                            if tray.active {
                                let _ = ShowWindow(control.0, SW_HIDE);
                            } else {
                                return Ok(());
                            }
                            continue;
                        }
                        READD => {
                            tray.register();
                            if !tray.active {
                                let _ = ShowWindow(control.0, SW_SHOW);
                            }
                            continue;
                        }
                        TRAY_EVENT => {
                            let event = (msg.lParam.0 as u32) & 0xffff;
                            let command = match event {
                                WM_CONTEXTMENU | WM_RBUTTONUP => {
                                    let mut point = POINT {
                                        x: msg.wParam.0 as i16 as i32,
                                        y: (msg.wParam.0 >> 16) as i16 as i32,
                                    };
                                    if event == WM_RBUTTONUP || point.x == -1 && point.y == -1 {
                                        let _ = GetCursorPos(&mut point);
                                    }
                                    ui::popup(control.0, point, &known, &profiles)?
                                }
                                1024 | 1025 | WM_LBUTTONDBLCLK => ui::OPEN,
                                _ => 0,
                            };
                            if command != 0 {
                                PostMessageW(Some(control.0), TOGGLE, WPARAM(command), LPARAM(0))?;
                            }
                            continue;
                        }
                        TOGGLE => {
                            let mut command = msg.wParam.0 & 0xffff;
                            let selected = panel.selected().and_then(|i| known.get(i));
                            match command {
                                ui::OPEN => {
                                    let _ = ShowWindow(control.0, SW_RESTORE);
                                    let _ = SetForegroundWindow(control.0);
                                    continue;
                                }
                                ui::EXIT => return Ok(()),
                                ui::SELECT => {
                                    panel.show(selected.and_then(|d| profiles.get(&d.id)));
                                    continue;
                                }
                                ui::PAUSE => {
                                    let Some(index) = panel.selected() else {
                                        continue;
                                    };
                                    command = index + 1;
                                }
                                ui::PICK => {
                                    if let Some(d) = selected {
                                        let result = (|| -> Result<(), Box<dyn Error>> {
                                            let Some(path) = ui::pick_file(control.0)? else {
                                                return Ok(());
                                            };
                                            if runtime.is_none() {
                                                runtime = Some(MediaRuntime::start()?);
                                            }
                                            let (_file, name) = validated(&path)?;
                                            settings::save_wallpaper(&d.id, &name)?;
                                            profiles.get_mut(&d.id).unwrap().0 = Some(path);
                                            retry.remove(&d.id);
                                            renderers.remove(&d.id);
                                            panel.show(profiles.get(&d.id));
                                            Ok(())
                                        })();
                                        if let Err(e) = result {
                                            let _ = MessageBoxW(
                                                Some(control.0),
                                                &HSTRING::from(e.to_string()),
                                                w!("Não foi possível aplicar o vídeo"),
                                                MB_OK | MB_ICONERROR,
                                            );
                                        }
                                    }
                                    break;
                                }
                                _ => {}
                            }
                            if command == AUTOSTART {
                                let enable = !settings::registered()?;
                                if let Err(e) = settings::set_startup(enable) {
                                    let _ = MessageBoxW(
                                        Some(control.0),
                                        &HSTRING::from(e.to_string()),
                                        w!("Brisa"),
                                        MB_OK | MB_ICONERROR,
                                    );
                                }
                                CheckMenuItem(
                                    menu,
                                    AUTOSTART as u32,
                                    if settings::registered()? {
                                        MF_CHECKED.0
                                    } else {
                                        MF_UNCHECKED.0
                                    },
                                );
                                break;
                            }
                            if let Some(d) = command.checked_sub(1).and_then(|i| known.get(i)) {
                                let pref = profiles.get_mut(&d.id).unwrap();
                                settings::save_pause(&d.id, !pref.1)?;
                                pref.1 = !pref.1;
                                panel.show(selected.and_then(|d| profiles.get(&d.id)));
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
                if IsDialogMessageW(control.0, &msg).as_bool() {
                    continue;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}
