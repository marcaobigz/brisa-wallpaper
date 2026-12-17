use super::*;
use std::{ffi::OsString, os::windows::ffi::OsStringExt, path::PathBuf};
use windows::{
    Win32::{
        Graphics::Gdi::{DEFAULT_GUI_FONT, GetStockObject},
        UI::{Controls::Dialogs::*, Shell::*},
    },
    core::{HSTRING, PCWSTR, PWSTR},
};

pub const SELECT: usize = 0x4000;
pub const PICK: usize = 0x4001;
pub const PAUSE: usize = 0x4002;
pub const OPEN: usize = 0x4003;
pub const EXIT: usize = 0x4004;
pub const TRAY: u32 = WM_APP + 6;

pub struct Panel {
    monitors: HWND,
    file: HWND,
    status: HWND,
    pause: HWND,
    pick: HWND,
}
impl Panel {
    pub unsafe fn new(parent: HWND) -> windows::core::Result<Self> {
        unsafe {
            let child = |class: PCWSTR,
                         label: PCWSTR,
                         style: WINDOW_STYLE,
                         x,
                         y,
                         width,
                         height,
                         id: usize|
             -> windows::core::Result<HWND> {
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
                    Some(WPARAM(GetStockObject(DEFAULT_GUI_FONT).0 as usize)),
                    Some(LPARAM(1)),
                );
                Ok(hwnd)
            };
            child(
                w!("STATIC"),
                w!("Monitor"),
                Default::default(),
                16,
                14,
                80,
                22,
                0,
            )?;
            let monitors = child(
                w!("COMBOBOX"),
                PCWSTR::null(),
                WS_TABSTOP | WS_VSCROLL | WINDOW_STYLE(CBS_DROPDOWNLIST as u32),
                100,
                10,
                320,
                180,
                SELECT,
            )?;
            let file = child(
                w!("STATIC"),
                PCWSTR::null(),
                Default::default(),
                16,
                53,
                460,
                21,
                0,
            )?;
            let status = child(
                w!("STATIC"),
                PCWSTR::null(),
                Default::default(),
                16,
                76,
                460,
                20,
                0,
            )?;
            let pick = child(
                w!("BUTTON"),
                w!("Escolher vídeo…"),
                WS_TABSTOP,
                16,
                98,
                155,
                32,
                PICK,
            )?;
            let pause = child(
                w!("BUTTON"),
                w!("Pausar"),
                WS_TABSTOP,
                185,
                98,
                155,
                32,
                PAUSE,
            )?;
            Ok(Self {
                monitors,
                file,
                status,
                pause,
                pick,
            })
        }
    }
    pub fn status(&self, text: &str) {
        unsafe {
            let _ = SetWindowTextW(self.status, &HSTRING::from(text));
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
                    "{}   ·   {} × {}",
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
    pub unsafe fn new(hwnd: HWND) -> windows::core::Result<Self> {
        unsafe {
            let mut data = NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: 1,
                uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
                uCallbackMessage: TRAY,
                hIcon: LoadIconW(None, IDI_APPLICATION)?,
                ..Default::default()
            };
            for (i, c) in "Brisa Wallpaper".encode_utf16().enumerate() {
                data.szTip[i] = c;
            }
            let mut tray = Self {
                data,
                active: false,
            };
            tray.register();
            Ok(tray)
        }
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
            AppendMenuW(menu, MF_STRING, OPEN, w!("Abrir Brisa"))?;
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
            AppendMenuW(menu, MF_STRING, EXIT, w!("Sair do Brisa"))?;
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
