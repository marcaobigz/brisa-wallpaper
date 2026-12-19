use super::*;
use std::{ffi::OsString, os::windows::ffi::OsStringExt, path::PathBuf};
use windows::{
    Win32::{
        Graphics::Gdi::*,
        UI::{
            Controls::{self, Dialogs::*},
            Shell::*,
        },
    },
    core::{HSTRING, PCWSTR, PWSTR},
};

pub const SELECT: usize = 0x4000;
pub const PICK: usize = 0x4001;
pub const PAUSE: usize = 0x4002;
pub const OPEN: usize = 0x4003;
pub const EXIT: usize = 0x4004;
pub const SPEED: usize = 0x4005;
pub const POSITION: usize = 0x4006;
pub const APPLY_COLOR: usize = 0x4007;
pub const RESTORE_COLOR: usize = 0x4008;
pub const AUTO_COLOR: usize = 0x4009;
pub const POSITION_GRID: usize = 0x4020;
pub const FRAME: usize = 0x4010;
const FRAME_SET: u32 = WM_APP + 20;
pub const TRAY: u32 = WM_APP + 6;

pub fn background() -> HBRUSH {
    static BRUSH: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    HBRUSH(*BRUSH.get_or_init(|| unsafe { CreateSolidBrush(COLORREF(0x00130908)).0 as usize }) as _)
}
pub fn sidebar_brush() -> HBRUSH {
    static BRUSH: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    HBRUSH(*BRUSH.get_or_init(|| unsafe { CreateSolidBrush(COLORREF(0x00170d10)).0 as usize }) as _)
}
pub fn panel_brush() -> HBRUSH {
    static BRUSH: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    HBRUSH(*BRUSH.get_or_init(|| unsafe { CreateSolidBrush(COLORREF(0x001a1010)).0 as usize }) as _)
}

pub unsafe fn draw_button(item: &Controls::DRAWITEMSTRUCT) {
    unsafe {
        FillRect(
            item.hDC,
            &item.rcItem,
            if item.CtlID as usize == APPLY_COLOR || item.CtlID as usize == RESTORE_COLOR {
                panel_brush()
            } else {
                background()
            },
        );
        let primary = item.CtlID as usize == PICK;
        let disabled = item.itemState.0 & Controls::ODS_DISABLED.0 != 0;
        let pressed = item.itemState.0 & Controls::ODS_SELECTED.0 != 0;
        let color = if disabled {
            0x003c3540
        } else if primary && pressed {
            0x00453dce
        } else if primary {
            0x005360ff
        } else if pressed {
            0x00513c42
        } else {
            0x00352b31
        };
        let brush = CreateSolidBrush(COLORREF(color));
        let old = SelectObject(item.hDC, brush.into());
        let pen = SelectObject(item.hDC, GetStockObject(NULL_PEN));
        let r = item.rcItem;
        let _ = RoundRect(item.hDC, r.left, r.top, r.right, r.bottom, 10, 10);
        let font = SendMessageW(item.hwndItem, WM_GETFONT, None, None);
        let previous_font = if font.0 != 0 {
            Some(SelectObject(item.hDC, HGDIOBJ(font.0 as _)))
        } else {
            None
        };
        SetBkMode(item.hDC, TRANSPARENT);
        SetTextColor(
            item.hDC,
            if disabled {
                COLORREF(0x008b8585)
            } else {
                COLORREF(0x00ffffff)
            },
        );
        let mut text = [0u16; 128];
        let count = GetWindowTextW(item.hwndItem, &mut text).max(0) as usize;
        let mut text_rect = r;
        DrawTextW(
            item.hDC,
            &mut text[..count],
            &mut text_rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        if let Some(font) = previous_font {
            SelectObject(item.hDC, font);
        }
        SelectObject(item.hDC, old);
        SelectObject(item.hDC, pen);
        let _ = DeleteObject(brush.into());
    }
}

struct FrameState {
    current: f32,
    target: u32,
}

unsafe extern "system" fn frame_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut FrameState;
        if msg == WM_NCCREATE {
            let state = Box::new(FrameState {
                current: 1.0,
                target: 1,
            });
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);
            return LRESULT(1);
        }
        if ptr.is_null() {
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        let state = &mut *ptr;
        match msg {
            FRAME_SET => {
                state.target = (wp.0 as u32).min(2);
                SetTimer(Some(hwnd), 2, 16, None);
                LRESULT(0)
            }
            WM_TIMER => {
                let delta = state.target as f32 - state.current;
                if delta.abs() < 0.02 {
                    state.current = state.target as f32;
                    let _ = KillTimer(Some(hwnd), 2);
                } else {
                    state.current += delta * 0.3;
                }
                let _ = InvalidateRect(Some(hwnd), None, false);
                LRESULT(0)
            }
            WM_LBUTTONUP | WM_KEYDOWN => {
                let next = if msg == WM_LBUTTONUP {
                    let mut rect = RECT::default();
                    let _ = GetClientRect(hwnd, &mut rect);
                    let x = (lp.0 as i16 as i32).clamp(0, (rect.right - 1).max(0));
                    (x * 3 / rect.right.max(1)) as u32
                } else if wp.0 == 0x25 {
                    state.target.saturating_sub(1)
                } else if wp.0 == 0x27 {
                    (state.target + 1).min(2)
                } else {
                    return DefWindowProcW(hwnd, msg, wp, lp);
                };
                let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(hwnd));
                let _ = PostMessageW(
                    GetParent(hwnd).ok(),
                    WM_COMMAND,
                    WPARAM(FRAME + next as usize),
                    LPARAM(0),
                );
                LRESULT(0)
            }
            WM_GETDLGCODE => LRESULT(1),
            WM_PAINT => {
                let mut paint = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut paint);
                let mut rect = RECT::default();
                let _ = GetClientRect(hwnd, &mut rect);
                let track = CreateSolidBrush(COLORREF(0x00312925));
                let highlight = CreateSolidBrush(COLORREF(0x00502d9b));
                let old = SelectObject(dc, track.into());
                let pen = SelectObject(dc, GetStockObject(NULL_PEN));
                let _ = RoundRect(dc, 0, 0, rect.right, rect.bottom, 12, 12);
                SelectObject(dc, highlight.into());
                let width = rect.right / 3;
                let left = (state.current * width as f32) as i32;
                let _ = RoundRect(dc, left, 0, left + width, rect.bottom, 12, 12);
                SetBkMode(dc, TRANSPARENT);
                SetTextColor(dc, COLORREF(0x00ffffff));
                let font = SendMessageW(hwnd, WM_GETFONT, None, None);
                if font.0 != 0 {
                    SelectObject(dc, HGDIOBJ(font.0 as _));
                }
                for (i, label) in ["Preencher", "Ajustar", "Esticar"].iter().enumerate() {
                    let mut text: Vec<u16> = label.encode_utf16().collect();
                    let mut cell = RECT {
                        left: i as i32 * width,
                        top: 0,
                        right: (i as i32 + 1) * width,
                        bottom: rect.bottom,
                    };
                    DrawTextW(
                        dc,
                        &mut text,
                        &mut cell,
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                    );
                }
                SelectObject(dc, old);
                SelectObject(dc, pen);
                let _ = DeleteObject(track.into());
                let _ = DeleteObject(highlight.into());
                let _ = EndPaint(hwnd, &paint);
                LRESULT(0)
            }
            WM_NCDESTROY => {
                let _ = KillTimer(Some(hwnd), 2);
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(ptr));
                DefWindowProcW(hwnd, msg, wp, lp)
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

pub struct BrandIcon(pub HICON);
impl BrandIcon {
    pub fn load(size: i32) -> windows::core::Result<Self> {
        let data = include_bytes!("../assets/wallbz.ico");
        let entry = if size <= 16 { 6 } else { 22 };
        let length = u32::from_le_bytes(data[entry + 8..entry + 12].try_into().unwrap()) as usize;
        let offset = u32::from_le_bytes(data[entry + 12..entry + 16].try_into().unwrap()) as usize;
        unsafe {
            Ok(Self(CreateIconFromResourceEx(
                &data[offset..offset + length],
                true,
                0x00030000,
                size,
                size,
                LR_DEFAULTCOLOR,
            )?))
        }
    }
}
impl Drop for BrandIcon {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyIcon(self.0);
        }
    }
}

pub struct Panel {
    heading_font: HFONT,
    body_font: HFONT,
    font_handles: [HANDLE; 2],
    monitors: HWND,
    file: HWND,
    status: HWND,
    pause: HWND,
    pick: HWND,
    monitor_info: HWND,
    pub preview: HWND,
    pub preview_video: HWND,
    speed: HWND,
    position: HWND,
    position_buttons: [HWND; 9],
    primary_color: HWND,
    auto_color: HWND,
}
impl Panel {
    pub unsafe fn new(parent: HWND) -> windows::core::Result<Self> {
        unsafe {
            let bold = include_bytes!("../assets/FyroSansText-Bold.otf");
            let regular = include_bytes!("../assets/FyroSansText-Regular.otf");
            let mut count = 0u32;
            let fonts = [
                AddFontMemResourceEx(bold.as_ptr().cast(), bold.len() as u32, None, &mut count),
                AddFontMemResourceEx(
                    regular.as_ptr().cast(),
                    regular.len() as u32,
                    None,
                    &mut count,
                ),
            ];
            let body = CreateFontW(
                -16,
                0,
                0,
                0,
                FW_NORMAL.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                DEFAULT_PITCH.0 as u32,
                w!("Fyro Sans Text"),
            );
            let child = |class: PCWSTR,
                         label: PCWSTR,
                         style: WINDOW_STYLE,
                         x,
                         y,
                         width,
                         height,
                         id: usize|
             -> windows::core::Result<HWND> {
                let (x, y, width, height) = match (x, y) {
                    (190, 48) => (250, 45, 625, 350),
                    (190, 355) => (250, 410, 625, 28),
                    (190, 401) => (250, 475, 80, 22),
                    (265, 397) => (250, 550, 215, 180),
                    (190, 443) => (250, 480, 625, 21),
                    (190, 473) => (250, 510, 625, 20),
                    (190, 520) => (490, 550, 190, 38),
                    (360, 520) => (695, 550, 140, 38),
                    (24, 18) => (100, 18, 120, 42),
                    (27, 61) => (100, 55, 120, 24),
                    (27, 142) => (38, 140, 160, 24),
                    (x, y) if x >= 730 => (x + 175, y, width, height),
                    _ => (x, y, width, height),
                };
                let hwnd = CreateWindowExW(
                    Default::default(),
                    class,
                    label,
                    WS_CHILD | WS_VISIBLE | style,
                    x,
                    y,
                    width,
                    height,
                    Some(parent),
                    Some(HMENU(id as _)),
                    None,
                    None,
                )?;
                SendMessageW(
                    hwnd,
                    WM_SETFONT,
                    Some(WPARAM(body.0 as usize)),
                    Some(LPARAM(1)),
                );
                Ok(hwnd)
            };
            let preview = child(
                w!("STATIC"),
                w!("Selecione um vídeo"),
                WINDOW_STYLE(1),
                190,
                48,
                520,
                292,
                0,
            )?;
            let preview_video = CreateWindowExW(
                Default::default(),
                w!("STATIC"),
                None,
                WS_CHILD | WS_VISIBLE,
                0,
                0,
                520,
                292,
                Some(preview),
                None,
                None,
                None,
            )?;
            let brand = child(
                w!("STATIC"),
                w!("WallbZ"),
                Default::default(),
                24,
                18,
                140,
                42,
                0,
            )?;
            let heading = CreateFontW(
                -30,
                0,
                0,
                0,
                FW_SEMIBOLD.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                DEFAULT_PITCH.0 as u32,
                w!("Fyro Sans Text"),
            );
            SendMessageW(
                brand,
                WM_SETFONT,
                Some(WPARAM(heading.0 as usize)),
                Some(LPARAM(1)),
            );
            child(
                w!("STATIC"),
                w!("by BigZ Studio"),
                Default::default(),
                27,
                61,
                140,
                24,
                0,
            )?;
            child(
                w!("STATIC"),
                w!(""),
                Default::default(),
                190,
                401,
                80,
                22,
                0,
            )?;
            let monitors = child(
                w!("COMBOBOX"),
                PCWSTR::null(),
                WS_TABSTOP | WS_VSCROLL | WINDOW_STYLE(CBS_DROPDOWNLIST as u32),
                265,
                397,
                240,
                180,
                SELECT,
            )?;
            let file = child(
                w!("STATIC"),
                PCWSTR::null(),
                WINDOW_STYLE(0x0000_4000),
                190,
                443,
                520,
                21,
                0,
            )?;
            let status = child(
                w!("STATIC"),
                PCWSTR::null(),
                Default::default(),
                190,
                473,
                520,
                20,
                0,
            )?;
            let monitor_info = child(
                w!("STATIC"),
                w!(""),
                Default::default(),
                190,
                355,
                520,
                28,
                0,
            )?;
            let pick = child(
                w!("BUTTON"),
                w!("Selecionar vídeo..."),
                WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32),
                190,
                520,
                155,
                32,
                PICK,
            )?;
            let pause = child(
                w!("BUTTON"),
                w!("Pausar"),
                WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32),
                360,
                520,
                155,
                32,
                PAUSE,
            )?;
            child(
                w!("STATIC"),
                w!("Wallpapers"),
                Default::default(),
                27,
                142,
                140,
                24,
                0,
            )?;
            child(
                w!("STATIC"),
                w!("Enquadramento"),
                Default::default(),
                745,
                54,
                220,
                28,
                0,
            )?;
            let instance = GetModuleHandleW(None)?;
            let class = WNDCLASSW {
                lpfnWndProc: Some(frame_proc),
                hInstance: instance.into(),
                lpszClassName: w!("WallbzFrameBar"),
                ..Default::default()
            };
            if RegisterClassW(&class) == 0 {
                return Err(windows::core::Error::from_thread());
            }
            child(
                w!("WallbzFrameBar"),
                w!("Enquadramento"),
                WS_TABSTOP,
                745,
                90,
                300,
                36,
                FRAME,
            )?;
            child(
                w!("STATIC"),
                w!("Posição"),
                Default::default(),
                745,
                155,
                220,
                28,
                0,
            )?;
            let position = child(
                w!("COMBOBOX"),
                PCWSTR::null(),
                WS_TABSTOP | WS_VSCROLL | WINDOW_STYLE(CBS_DROPDOWNLIST as u32),
                855,
                211,
                190,
                260,
                POSITION,
            )?;
            for label in [
                w!("Superior esquerda"),
                w!("Superior centro"),
                w!("Superior direita"),
                w!("Centro esquerda"),
                w!("Centralizado"),
                w!("Centro direita"),
                w!("Inferior esquerda"),
                w!("Inferior centro"),
                w!("Inferior direita"),
            ] {
                SendMessageW(position, CB_ADDSTRING, None, Some(LPARAM(label.0 as isize)));
            }
            let mut grid = [HWND::default(); 9];
            for (i, button) in grid.iter_mut().enumerate() {
                *button = child(
                    w!("BUTTON"),
                    w!(""),
                    WS_TABSTOP
                        | WINDOW_STYLE(BS_AUTORADIOBUTTON as u32)
                        | if i == 0 { WS_GROUP } else { WINDOW_STYLE(0) },
                    745 + (i % 3) as i32 * 30,
                    185 + (i / 3) as i32 * 30,
                    26,
                    26,
                    POSITION_GRID + i,
                )?;
            }
            child(
                w!("STATIC"),
                w!("Velocidade"),
                Default::default(),
                745,
                295,
                220,
                28,
                0,
            )?;
            let common = Controls::INITCOMMONCONTROLSEX {
                dwSize: size_of::<Controls::INITCOMMONCONTROLSEX>() as u32,
                dwICC: Controls::ICC_BAR_CLASSES,
            };
            Controls::InitCommonControlsEx(&common).ok()?;
            let speed = child(
                Controls::TRACKBAR_CLASSW,
                PCWSTR::null(),
                WS_TABSTOP | WINDOW_STYLE(Controls::TBS_AUTOTICKS),
                745,
                325,
                280,
                30,
                SPEED,
            )?;
            SendMessageW(
                speed,
                Controls::TBM_SETRANGEMAX,
                Some(WPARAM(1)),
                Some(LPARAM(2)),
            );
            child(
                w!("STATIC"),
                w!("0,5x                       1x                        1,5x"),
                Default::default(),
                745,
                352,
                280,
                20,
                0,
            )?;
            child(
                w!("STATIC"),
                w!("Cores do Windows"),
                Default::default(),
                745,
                382,
                220,
                28,
                0,
            )?;
            let primary_color = child(
                w!("STATIC"),
                w!("Cor do vídeo indisponível"),
                Default::default(),
                745,
                415,
                270,
                24,
                0,
            )?;
            let auto_color = child(
                w!("BUTTON"),
                w!("Atualizar ao trocar wallpaper"),
                WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
                745,
                442,
                275,
                24,
                AUTO_COLOR,
            )?;
            child(
                w!("BUTTON"),
                w!("Aplicar cor"),
                WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32),
                745,
                475,
                125,
                32,
                APPLY_COLOR,
            )?;
            child(
                w!("BUTTON"),
                w!("Restaurar cor"),
                WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32),
                880,
                475,
                135,
                32,
                RESTORE_COLOR,
            )?;
            Ok(Self {
                heading_font: heading,
                body_font: body,
                font_handles: fonts,
                monitors,
                file,
                status,
                pause,
                pick,
                monitor_info,
                preview,
                preview_video,
                speed,
                position,
                position_buttons: grid,
                primary_color,
                auto_color,
            })
        }
    }
    pub fn status(&self, text: &str) {
        unsafe {
            let _ = SetWindowTextW(self.status, &HSTRING::from(text));
        }
    }
    pub fn show_primary_color(&self, color: Option<[u8; 3]>) {
        let text = color
            .map(|c| format!("Cor do vídeo: #{:02X}{:02X}{:02X}", c[0], c[1], c[2]))
            .unwrap_or_else(|| "Cor do vídeo indisponível".to_string());
        unsafe {
            let _ = SetWindowTextW(self.primary_color, &HSTRING::from(text));
        }
    }
    pub fn show_auto_color(&self, enabled: bool) {
        unsafe {
            SendMessageW(
                self.auto_color,
                BM_SETCHECK,
                Some(WPARAM(usize::from(enabled))),
                None,
            );
        }
    }
    pub fn show_color_error(&self) {
        unsafe {
            let _ = SetWindowTextW(
                self.primary_color,
                w!("Não foi possível atualizar a cor do Windows."),
            );
        }
    }
    pub fn show_speed(&self, value: f32) {
        let index = if value == 0.5 {
            0
        } else if value == 1.5 {
            2
        } else {
            1
        };
        unsafe {
            SendMessageW(
                self.speed,
                Controls::TBM_SETPOS,
                Some(WPARAM(1)),
                Some(LPARAM(index as isize)),
            );
        }
    }
    pub fn show_position(&self, value: u32) {
        unsafe {
            SendMessageW(
                self.position,
                CB_SETCURSEL,
                Some(WPARAM(value.min(8) as usize)),
                None,
            );
            for (i, button) in self.position_buttons.iter().enumerate() {
                SendMessageW(
                    *button,
                    BM_SETCHECK,
                    Some(WPARAM(usize::from(i == value.min(8) as usize))),
                    None,
                );
            }
        }
    }
    pub fn selected_position(&self) -> u32 {
        let value = unsafe { SendMessageW(self.position, CB_GETCURSEL, None, None).0 };
        if (0..=8).contains(&value) {
            value as u32
        } else {
            4
        }
    }
    pub fn show_frame(&self, parent: HWND, value: u32) {
        unsafe {
            if let Ok(bar) = GetDlgItem(Some(parent), FRAME as i32) {
                SendMessageW(bar, FRAME_SET, Some(WPARAM(value as usize)), None);
            }
        }
    }
    pub fn selected_speed(&self) -> f32 {
        match unsafe { SendMessageW(self.speed, WM_USER, None, None).0 } {
            0 => 0.5,
            2 => 1.5,
            _ => 1.0,
        }
    }
    pub fn show_monitor(&self, display: Option<&displays::Display>) {
        if let Some(d) = display {
            let size = (
                (d.rect.right - d.rect.left).max(0) as u32,
                (d.rect.bottom - d.rect.top).max(0) as u32,
            );
            let (x, y, width, height) = media::video_rect((625, 350), size, false);
            unsafe {
                let _ = MoveWindow(
                    self.preview,
                    250 + x,
                    45 + y,
                    width as i32,
                    height as i32,
                    true,
                );
            }
        }
        let text = display
            .map(|d| {
                let width = d.rect.right - d.rect.left;
                let height = d.rect.bottom - d.rect.top;
                let mut a = width.unsigned_abs();
                let mut b = height.unsigned_abs();
                while b != 0 {
                    (a, b) = (b, a % b);
                }
                let ratio = if a == 0 {
                    String::new()
                } else {
                    format!("  |  {}:{}", width / a as i32, height / a as i32)
                };
                let rate = d
                    .refresh_hz
                    .map(|hz| format!("  |  {hz} Hz"))
                    .unwrap_or_default();
                format!(
                    "{}  |  {} x {}{}{}{}",
                    d.name.trim_start_matches(r"\\.\"),
                    width,
                    height,
                    rate,
                    ratio,
                    if d.primary { "  |  Principal" } else { "" }
                )
            })
            .unwrap_or_default();
        unsafe {
            let _ = SetWindowTextW(self.monitor_info, &HSTRING::from(text));
        }
    }
    pub fn selected(&self) -> Option<usize> {
        unsafe { usize::try_from(SendMessageW(self.monitors, CB_GETCURSEL, None, None).0).ok() }
    }
    pub fn populate(&self, screens: &[displays::Display], selected: usize) {
        unsafe {
            SendMessageW(self.monitors, CB_RESETCONTENT, None, None);
            for d in screens {
                let label = HSTRING::from(format!(
                    "{}   -   {} x {}",
                    d.name.trim_start_matches(r"\\.\"),
                    d.rect.right - d.rect.left,
                    d.rect.bottom - d.rect.top
                ));
                SendMessageW(
                    self.monitors,
                    CB_ADDSTRING,
                    None,
                    Some(LPARAM(label.as_ptr() as isize)),
                );
            }
            SendMessageW(self.monitors, CB_SETCURSEL, Some(WPARAM(selected)), None);
        }
    }
    pub fn show(&self, profile: Option<&(Option<PathBuf>, bool)>) {
        unsafe {
            let text = profile
                .and_then(|p| p.0.as_ref())
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "Nenhum vídeo selecionado".into());
            let _ = SetWindowTextW(self.file, &HSTRING::from(text));
            let paused = profile.is_some_and(|p| p.1);
            let _ = SetWindowTextW(
                self.pause,
                if paused { w!("Retomar") } else { w!("Pausar") },
            );
            use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
            let _ = EnableWindow(self.pick, profile.is_some());
            let _ = EnableWindow(self.pause, profile.is_some_and(|p| p.0.is_some()));
        }
    }
}

impl Drop for Panel {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.heading_font.into());
            let _ = DeleteObject(self.body_font.into());
            for handle in self.font_handles {
                if !handle.is_invalid() {
                    let _ = RemoveFontMemResourceEx(handle);
                }
            }
        }
    }
}

pub fn pick_file(hwnd: HWND) -> Result<Option<PathBuf>, Box<dyn Error>> {
    let mut buf = vec![0u16; 32768];
    let mut dialog = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd,
        lpstrFilter: w!("Vídeos MP4 (*.mp4)\0*.mp4\0"),
        lpstrTitle: w!("Escolher vídeo para o monitor"),
        nFilterIndex: 1,
        lpstrFile: PWSTR(buf.as_mut_ptr()),
        nMaxFile: buf.len() as u32,
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER,
        ..Default::default()
    };
    unsafe {
        if !GetOpenFileNameW(&mut dialog).as_bool() {
            let error = CommDlgExtendedError().0;
            if error == 0 {
                return Ok(None);
            }
            return Err(format!("Falha no seletor de arquivos ({error}).").into());
        }
    }
    Ok(Some(
        OsString::from_wide(&buf[..buf.iter().position(|&v| v == 0).unwrap_or(buf.len())]).into(),
    ))
}

pub struct Tray {
    data: NOTIFYICONDATAW,
    pub active: bool,
}
impl Tray {
    pub fn new(hwnd: HWND, icon: HICON) -> windows::core::Result<Self> {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
            uCallbackMessage: TRAY,
            hIcon: icon,
            ..Default::default()
        };
        for (i, c) in "WallbZ · by BigZ Studio".encode_utf16().enumerate() {
            data.szTip[i] = c;
        }
        let mut tray = Self {
            data,
            active: false,
        };
        tray.register();
        Ok(tray)
    }
    pub fn register(&mut self) {
        unsafe {
            self.active = Shell_NotifyIconW(NIM_ADD, &self.data).as_bool();
            if self.active {
                self.data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
                let _ = Shell_NotifyIconW(NIM_SETVERSION, &self.data);
            }
        }
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &self.data);
        }
    }
}

pub fn popup(
    hwnd: HWND,
    point: POINT,
    screens: &[displays::Display],
    profiles: &std::collections::HashMap<String, (Option<PathBuf>, bool)>,
) -> windows::core::Result<usize> {
    unsafe {
        let menu = CreatePopupMenu()?;
        let result = (|| {
            AppendMenuW(menu, MF_STRING, OPEN, w!("Abrir WallbZ"))?;
            for (i, d) in screens.iter().enumerate() {
                let profile = profiles.get(&d.id);
                let action = if profile.is_some_and(|p| p.1) {
                    "Retomar"
                } else {
                    "Pausar"
                };
                let flags = if profile.is_some_and(|p| p.0.is_some()) {
                    MF_STRING
                } else {
                    MF_GRAYED
                };
                AppendMenuW(
                    menu,
                    flags,
                    i + 1,
                    &HSTRING::from(format!("{action} {}", d.name.trim_start_matches(r"\\.\"))),
                )?;
            }
            AppendMenuW(menu, MF_SEPARATOR, 0, None)?;
            AppendMenuW(menu, MF_STRING, EXIT, w!("Sair do WallbZ"))?;
            let _ = SetForegroundWindow(hwnd);
            let command = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                point.x,
                point.y,
                None,
                hwnd,
                None,
            )
            .0;
            let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
            Ok(command as usize)
        })();
        let _ = DestroyMenu(menu);
        result
    }
}
