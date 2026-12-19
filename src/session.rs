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
            WM_ERASEBKGND => {
                use windows::Win32::Graphics::Gdi::*;
                let dc = HDC(wp.0 as _);
                let mut rect = RECT::default();
                let _ = GetClientRect(hwnd, &mut rect);
                FillRect(dc, &rect, ui::background());
                let sidebar = RECT {
                    left: 0,
                    top: 0,
                    right: 220,
                    bottom: rect.bottom,
                };
                FillRect(dc, &sidebar, ui::sidebar_brush());
                // Display the same approved symbol used by the window and tray.
                if let Ok(icon) = ui::BrandIcon::load(64) {
                    let _ = DrawIconEx(dc, 32, 12, icon.0, 58, 58, 0, None, DI_NORMAL);
                }
                let brush = SelectObject(dc, ui::panel_brush().into());
                let pen = SelectObject(dc, GetStockObject(NULL_PEN));
                let _ = RoundRect(dc, 900, 32, 1235, 630, 18, 18);
                SelectObject(dc, pen);
                SelectObject(dc, brush);
                return LRESULT(1);
            }
            WM_DRAWITEM if lp.0 != 0 => {
                ui::draw_button(&*(lp.0 as *const windows::Win32::UI::Controls::DRAWITEMSTRUCT));
                return LRESULT(1);
            }
            WM_CTLCOLORSTATIC => {
                use windows::Win32::Graphics::Gdi::{HDC, SetBkMode, SetTextColor, TRANSPARENT};
                let dc = HDC(wp.0 as _);
                SetTextColor(dc, COLORREF(0x00f6f4f1));
                SetBkMode(dc, TRANSPARENT);
                let mut rect = RECT::default();
                let control = HWND(lp.0 as _);
                if GetWindowRect(control, &mut rect).is_ok() {
                    let mut point = POINT {
                        x: rect.left,
                        y: rect.top,
                    };
                    if ScreenToClient(hwnd, &mut point).as_bool() {
                        if point.x < 220 {
                            return LRESULT(ui::sidebar_brush().0 as isize);
                        }
                        if point.x >= 900 {
                            return LRESULT(ui::panel_brush().0 as isize);
                        }
                    }
                }
                return LRESULT(ui::background().0 as isize);
            }
            WM_CLOSE => CLOSE,
            WM_HSCROLL
                if !lp.0.eq(&0)
                    && GetDlgCtrlID(HWND(lp.0 as _)) == ui::SPEED as i32
                    && (wp.0 & 0xffff) == windows::Win32::UI::Controls::TB_ENDTRACK as usize =>
            {
                let _ = PostMessageW(Some(hwnd), TOGGLE, WPARAM(ui::SPEED | (1 << 16)), LPARAM(0));
                return LRESULT(0);
            }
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

#[derive(Clone, Copy)]
enum RestoreFrame {
    Starting(i64),
    Pausing(i64),
    Seeking,
}
struct Renderer {
    restore: Option<RestoreFrame>,
    covered_since: Option<Instant>,
    player: IMFPMediaPlayer,
    surface: Window,
    _viewport: Window,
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
        paused_position: Option<i64>,
    ) -> Result<Self, Box<dyn Error>> {
        unsafe {
            let (file, name) = validated(path)?;
            let r = display.rect;
            let mut origin = POINT {
                x: r.left,
                y: r.top,
            };
            ScreenToClient(host, &mut origin).ok()?;
            let viewport = Window(CreateWindowExW(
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
            let mode = settings::frame(&display.id)?;
            let (width, height) = ((r.right - r.left) as u32, (r.bottom - r.top) as u32);
            let video = media::video_size(&name)?;
            let (x, y, w, h) = if mode == 2 {
                (0, 0, width, height)
            } else {
                media::video_rect_at(
                    (width, height),
                    video,
                    mode == 0,
                    settings::position(&display.id)?,
                )
            };
            let surface = Window(CreateWindowExW(
                WS_EX_NOACTIVATE,
                w!("STATIC"),
                None,
                WS_CHILD
                    | if paused_position.is_some() {
                        WINDOW_STYLE(0)
                    } else {
                        WS_VISIBLE
                    },
                x,
                y,
                w as i32,
                h as i32,
                Some(viewport.0),
                None,
                None,
                None,
            )?);
            let callback: IMFPMediaPlayerCallback = Events {
                control: control.0 as usize,
                serial,
                stretch: mode == 2,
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
                restore: paused_position.map(RestoreFrame::Starting),
                covered_since: None,
                player: player.ok_or("Falha ao criar player")?,
                surface,
                _viewport: viewport,
                _media: file,
                serial,
                paused: true,
            };
            renderer.player.SetMute(true)?;
            if paused_position.is_some() {
                renderer.player.Play()?;
            }
            Ok(renderer)
        }
    }
    fn position(&self) -> Option<i64> {
        let value = unsafe { self.player.GetPosition(&MFP_POSITIONTYPE_100NS) }.ok()?;
        i64::try_from(&value).ok().filter(|&position| position >= 0)
    }

    fn transport(&mut self, event: MFP_EVENT_TYPE) -> windows::core::Result<()> {
        unsafe {
            match (self.restore, event) {
                (Some(RestoreFrame::Starting(position)), MFP_EVENT_TYPE_PLAY) => {
                    self.player.Pause()?;
                    self.restore = Some(RestoreFrame::Pausing(position));
                }
                (Some(RestoreFrame::Pausing(position)), MFP_EVENT_TYPE_PAUSE) => {
                    self.player
                        .SetPosition(&MFP_POSITIONTYPE_100NS, &position.into())?;
                    self.restore = Some(RestoreFrame::Seeking);
                }
                (Some(RestoreFrame::Seeking), MFP_EVENT_TYPE_POSITION_SET) => {
                    let _ = ShowWindow(self.surface.0, SW_SHOWNA);
                    self.player.UpdateVideo()?;
                    self.restore = None;
                }
                _ => {}
            }
        }
        Ok(())
    }
    fn pause(&mut self, paused: bool) -> windows::core::Result<()> {
        if self.restore.is_none() && paused != self.paused {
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
            hbrBackground: ui::background(),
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
            w!("WallbZ · by BigZ Studio"),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1260,
            710,
            None,
            Some(menu),
            Some(module.into()),
            None,
        )?);
        let panel = ui::Panel::new(control.0)?;
        let mut auto_color = settings::automatic_color()?;
        panel.show_auto_color(auto_color);
        let icon = ui::BrandIcon::load(32)?;
        let tray_icon = ui::BrandIcon::load(16)?;
        SendMessageW(
            control.0,
            WM_SETICON,
            Some(WPARAM(1)),
            Some(LPARAM(icon.0.0 as isize)),
        );
        SendMessageW(
            control.0,
            WM_SETICON,
            Some(WPARAM(0)),
            Some(LPARAM(tray_icon.0.0 as isize)),
        );
        let mut tray = ui::Tray::new(control.0, tray_icon.0)?;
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
        let mut preview: Option<(PathBuf, IMFPMediaPlayer, usize)> = None;
        let mut preview_generation = 0usize;
        let mut preview_retry: Option<Instant> = None;
        let mut sampled_primary: Option<PathBuf> = None;
        let mut applied_primary: Option<(String, PathBuf)> = None;
        let mut auto_retry: Option<Instant> = None;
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
                        panel.show_monitor(current.get(selected));
                        if let Some(display) = current.get(selected) {
                            panel.show_speed(settings::speed(&display.id)?);
                            panel.show_frame(control.0, settings::frame(&display.id)?);
                            panel.show_position(settings::position(&display.id)?);
                        }
                        panel.show(current.get(selected).and_then(|d| profiles.get(&d.id)));
                        known = current;
                        dirty = false;
                        DrawMenuBar(control.0)?;
                    }
                    let chosen = panel
                        .selected()
                        .and_then(|i| known.get(i))
                        .and_then(|d| profiles.get(&d.id))
                        .and_then(|p| p.0.as_ref());
                    let desired = if IsWindowVisible(control.0).as_bool() {
                        chosen
                    } else {
                        None
                    };
                    if preview.as_ref().map(|p| &p.0) != desired
                        && preview_retry
                            .is_none_or(|until| Instant::now() >= until || desired.is_none())
                    {
                        if let Some((_, old, _)) = preview.take() {
                            let _ = old.Shutdown();
                        }
                        if let Some(path) = desired {
                            if runtime.is_none() {
                                runtime = Some(MediaRuntime::start()?);
                            }
                            preview_retry = Some(Instant::now() + Duration::from_secs(30));
                            if let Ok((_file, name)) = validated(path) {
                                let mut bounds = RECT::default();
                                GetClientRect(panel.preview, &mut bounds)?;
                                let display = panel.selected().and_then(|i| known.get(i));
                                let frame = display
                                    .map(|d| settings::frame(&d.id))
                                    .transpose()?
                                    .unwrap_or(1);
                                let dimensions = media::video_size(&name)?;
                                let size = (
                                    (bounds.right - bounds.left) as u32,
                                    (bounds.bottom - bounds.top) as u32,
                                );
                                let position = display
                                    .map(|d| settings::position(&d.id))
                                    .transpose()?
                                    .unwrap_or(4);
                                let (x, y, width, height) = if frame == 2 {
                                    (0, 0, size.0, size.1)
                                } else {
                                    media::video_rect_at(size, dimensions, frame == 0, position)
                                };
                                MoveWindow(
                                    panel.preview_video,
                                    x,
                                    y,
                                    width as i32,
                                    height as i32,
                                    true,
                                )?;
                                preview_generation = preview_generation.wrapping_add(1).max(1);
                                let preview_serial = usize::MAX - preview_generation;
                                let callback: IMFPMediaPlayerCallback = Events {
                                    control: control.0.0 as usize,
                                    serial: preview_serial,
                                    stretch: frame == 2,
                                }
                                .into();
                                let mut player = None;
                                if MFPCreateMediaPlayer(
                                    &name,
                                    false,
                                    MFP_CREATION_OPTIONS(0),
                                    &callback,
                                    Some(panel.preview_video),
                                    Some(&mut player),
                                )
                                .is_ok()
                                {
                                    if let Some(player) = player {
                                        let _ = player.SetMute(true);
                                        if player.Play().is_ok() {
                                            if let Some(display) =
                                                panel.selected().and_then(|i| known.get(i))
                                            {
                                                let _ =
                                                    player.SetRate(settings::speed(&display.id)?);
                                            }
                                            preview = Some((path.clone(), player, preview_serial));
                                            preview_retry = None;
                                        }
                                    }
                                }
                            }
                        }
                    }
                    let primary_key = known.iter().find(|d| d.primary).and_then(|d| {
                        profiles
                            .get(&d.id)
                            .and_then(|p| p.0.as_ref())
                            .map(|path| (d.id.clone(), path.clone()))
                    });
                    if auto_color
                        && primary_key != applied_primary
                        && auto_retry.is_none_or(|until| Instant::now() >= until)
                    {
                        if let Some((_, path)) = &primary_key {
                            let result = (|| -> Result<(), Box<dyn Error>> {
                                if runtime.is_none() {
                                    runtime = Some(MediaRuntime::start()?);
                                }
                                let (_file, name) = validated(path)?;
                                accent::apply(media::sample_color(&name)?)
                            })();
                            if result.is_ok() {
                                applied_primary = primary_key.clone();
                                auto_retry = None;
                            } else {
                                panel.show_color_error();
                                auto_retry = Some(Instant::now() + Duration::from_secs(30));
                            }
                        }
                    }
                    if IsWindowVisible(control.0).as_bool() {
                        let primary = known
                            .iter()
                            .find(|d| d.primary)
                            .and_then(|d| profiles.get(&d.id))
                            .and_then(|p| p.0.as_ref());
                        if primary != sampled_primary.as_ref() {
                            let color = if let Some(path) = primary {
                                if runtime.is_none() {
                                    runtime = Some(MediaRuntime::start()?);
                                }
                                validated(path)
                                    .ok()
                                    .and_then(|(_, name)| media::sample_color(&name).ok())
                            } else {
                                None
                            };
                            panel.show_primary_color(color);
                            sampled_primary = primary.cloned();
                        }
                        if auto_color && auto_retry.is_some() {
                            panel.show_color_error();
                        }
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
                            if (paused && !*manual)
                                || retry.get(&d.id).is_some_and(|t| Instant::now() < *t)
                            {
                                continue;
                            }
                            if runtime.is_none() {
                                runtime = Some(MediaRuntime::start()?);
                            }
                            serial += 1;
                            match desktop_host().and_then(|host| {
                                Renderer::new(
                                    path,
                                    control.0,
                                    host,
                                    d,
                                    serial,
                                    if *manual {
                                        Some(settings::paused_position(&d.id, path)?)
                                    } else {
                                        None
                                    },
                                )
                            }) {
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
                            } else if !paused {
                                let desired = settings::speed(&d.id)?;
                                if v.player
                                    .GetRate()
                                    .is_ok_and(|rate| (rate - desired).abs() > 0.01)
                                {
                                    let _ = v.player.SetRate(desired);
                                }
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
                            if let Some((_, player, _)) = preview.take() {
                                let _ = player.Shutdown();
                            }
                            preview_retry = None;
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
                                ui::EXIT => {
                                    if let Some((_, player, _)) = preview.take() {
                                        let _ = player.Shutdown();
                                    }
                                    return Ok(());
                                }
                                ui::SELECT => {
                                    if let Some((_, player, _)) = preview.take() {
                                        let _ = player.Shutdown();
                                    }
                                    preview_retry = None;
                                    panel.show_monitor(selected);
                                    if let Some(display) = selected {
                                        panel.show_speed(settings::speed(&display.id)?);
                                        panel.show_frame(control.0, settings::frame(&display.id)?);
                                        panel.show_position(settings::position(&display.id)?);
                                    }
                                    panel.show(selected.and_then(|d| profiles.get(&d.id)));
                                    continue;
                                }
                                ui::APPLY_COLOR | ui::RESTORE_COLOR => {
                                    let result: Result<(), Box<dyn Error>> = (|| {
                                        if command == ui::RESTORE_COLOR {
                                            settings::set_automatic_color(false)?;
                                            auto_color = false;
                                            panel.show_auto_color(false);
                                            applied_primary = None;
                                            auto_retry = None;
                                            accent::restore()?;
                                            return Ok(());
                                        }
                                        let display = known
                                            .iter()
                                            .find(|d| d.primary)
                                            .ok_or("Monitor principal indisponível.")?;
                                        let path = profiles
                                            .get(&display.id)
                                            .and_then(|p| p.0.as_ref())
                                            .ok_or("Escolha um vídeo para o monitor principal.")?;
                                        if runtime.is_none() {
                                            runtime = Some(MediaRuntime::start()?);
                                        }
                                        let (_file, name) = validated(path)?;
                                        accent::apply(media::sample_color(&name)?)
                                    })(
                                    );
                                    if let Err(error) = result {
                                        let _ = MessageBoxW(
                                            Some(control.0),
                                            &HSTRING::from(error.to_string()),
                                            w!("Cor do Windows"),
                                            MB_OK | MB_ICONERROR,
                                        );
                                    }
                                    continue;
                                }
                                ui::AUTO_COLOR => {
                                    let enabled = !auto_color;
                                    match settings::set_automatic_color(enabled) {
                                        Ok(()) => {
                                            auto_color = enabled;
                                            applied_primary = None;
                                            auto_retry = None;
                                        }
                                        Err(error) => {
                                            panel.show_auto_color(auto_color);
                                            let _ = MessageBoxW(
                                                Some(control.0),
                                                &HSTRING::from(error.to_string()),
                                                w!("Cor do Windows"),
                                                MB_OK | MB_ICONERROR,
                                            );
                                        }
                                    }
                                    break;
                                }
                                ui::SPEED if (msg.wParam.0 >> 16) == 1 => {
                                    if let Some(display) = selected {
                                        let value = panel.selected_speed();
                                        let player =
                                            renderers.get(&display.id).map(|r| &r.player).or_else(
                                                || preview.as_ref().map(|(_, player, _)| player),
                                            );
                                        match player {
                                            Some(player) if player.SetRate(value).is_ok() => {
                                                if let Some((_, preview_player, _)) = &preview {
                                                    if let Err(error) =
                                                        preview_player.SetRate(value)
                                                    {
                                                        eprintln!("Prévia: {error}");
                                                    }
                                                }
                                                settings::save_speed(&display.id, value)?;
                                            }
                                            _ => {
                                                panel.show_speed(settings::speed(&display.id)?);
                                                let _ = MessageBoxW(
                                                    Some(control.0),
                                                    w!(
                                                        "Esta velocidade não está disponível para o vídeo atual."
                                                    ),
                                                    w!("WallbZ"),
                                                    MB_OK | MB_ICONINFORMATION,
                                                );
                                            }
                                        }
                                    }
                                    continue;
                                }
                                ui::POSITION if (msg.wParam.0 >> 16) == 1 => {
                                    if let Some(display) = selected {
                                        panel.show_position(panel.selected_position());
                                        settings::save_position(
                                            &display.id,
                                            panel.selected_position(),
                                        )?;
                                        renderers.remove(&display.id);
                                        retry.remove(&display.id);
                                        if let Some((_, player, _)) = preview.take() {
                                            let _ = player.Shutdown();
                                        }
                                        preview_retry = None;
                                    }
                                    break;
                                }
                                ui::POSITION_GRID..=0x4028 => {
                                    if let Some(display) = selected {
                                        let value = (command - ui::POSITION_GRID) as u32;
                                        settings::save_position(&display.id, value)?;
                                        panel.show_position(value);
                                        renderers.remove(&display.id);
                                        retry.remove(&display.id);
                                        if let Some((_, player, _)) = preview.take() {
                                            let _ = player.Shutdown();
                                        }
                                        preview_retry = None;
                                    }
                                    break;
                                }
                                ui::FRAME..=0x4012 => {
                                    if let Some(display) = selected {
                                        let value = (command - ui::FRAME) as u32;
                                        settings::save_frame(&display.id, value)?;
                                        panel.show_frame(control.0, value);
                                        renderers.remove(&display.id);
                                        retry.remove(&display.id);
                                        if let Some((_, player, _)) = preview.take() {
                                            let _ = player.Shutdown();
                                        }
                                        preview_retry = None;
                                    }
                                    break;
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
                                            profiles.get_mut(&d.id).unwrap().0 =
                                                Some(PathBuf::from(name.to_os_string()));
                                            retry.remove(&d.id);
                                            preview_retry = None;
                                            if d.primary {
                                                applied_primary = None;
                                                auto_retry = None;
                                            }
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
                                        w!("WallbZ"),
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
                                let next = !pref.1;
                                let position = next
                                    .then(|| renderers.get(&d.id).and_then(Renderer::position))
                                    .flatten();
                                settings::save_pause(&d.id, next, pref.0.as_deref().zip(position))?;
                                pref.1 = next;
                                if next {
                                    renderers.remove(&d.id);
                                }
                                retry.remove(&d.id);
                                panel.show(selected.and_then(|d| profiles.get(&d.id)));
                            }
                            break;
                        }
                        TRANSPORT_EVENT => {
                            if let Some((id, renderer)) =
                                renderers.iter_mut().find(|(_, v)| v.serial == msg.wParam.0)
                                && let Err(error) =
                                    renderer.transport(MFP_EVENT_TYPE(msg.lParam.0 as i32))
                            {
                                eprintln!("Restauração do quadro: {error}");
                                let id = id.clone();
                                renderers.remove(&id);
                                retry.insert(id, Instant::now() + Duration::from_secs(3));
                            }
                            continue;
                        }
                        REPLAY | FAILED => {
                            if let Some((_, player, serial)) = &preview {
                                if msg.wParam.0 == *serial {
                                    if msg.message == REPLAY {
                                        let _ = player.Play();
                                    }
                                    continue;
                                }
                            }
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
