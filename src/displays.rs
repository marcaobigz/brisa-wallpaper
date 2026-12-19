use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        UI::WindowsAndMessaging::*,
    },
    core::{BOOL, PCWSTR},
};

#[derive(Clone, Debug, PartialEq)]
pub struct Display {
    pub id: String,
    pub name: String,
    pub rect: RECT,
    pub work: RECT,
    pub refresh_hz: Option<u32>,
    pub primary: bool,
}

fn string(buf: &[u16]) -> String {
    String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(buf.len())])
}

unsafe extern "system" fn collect(m: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
    unsafe {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(m, &mut info.monitorInfo).as_bool() {
            let name = string(&info.szDevice);
            let mut device = DISPLAY_DEVICEW {
                cb: size_of::<DISPLAY_DEVICEW>() as u32,
                ..Default::default()
            };
            let has_id =
                EnumDisplayDevicesW(PCWSTR(info.szDevice.as_ptr()), 0, &mut device, 1).as_bool();
            let id = if has_id && device.DeviceID[0] != 0 {
                string(&device.DeviceID)
            } else {
                name.clone()
            };
            let mut mode = DEVMODEW {
                dmSize: size_of::<DEVMODEW>() as u16,
                ..Default::default()
            };
            let refresh_hz = if EnumDisplaySettingsW(
                PCWSTR(info.szDevice.as_ptr()),
                ENUM_CURRENT_SETTINGS,
                &mut mode,
            )
            .as_bool()
                && mode.dmDisplayFrequency > 1
            {
                Some(mode.dmDisplayFrequency)
            } else {
                None
            };
            (*(data.0 as *mut Vec<Display>)).push(Display {
                id,
                name,
                rect: info.monitorInfo.rcMonitor,
                work: info.monitorInfo.rcWork,
                refresh_hz,
                primary: info.monitorInfo.dwFlags & 1 != 0,
            });
        }
    }
    true.into()
}

pub fn connected() -> windows::core::Result<Vec<Display>> {
    let mut displays = Vec::<Display>::new();
    unsafe {
        EnumDisplayMonitors(
            None,
            None,
            Some(collect),
            LPARAM(&mut displays as *mut _ as isize),
        )
        .ok()?;
    }
    displays.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(displays)
}

pub fn covers(outer: RECT, inner: RECT) -> bool {
    outer.left <= inner.left
        && outer.top <= inner.top
        && outer.right >= inner.right
        && outer.bottom >= inner.bottom
}

fn window_bounds(hwnd: HWND) -> Option<(RECT, bool)> {
    unsafe {
        let mut cloaked = 0u32;
        if hwnd.is_invalid()
            || !IsWindowVisible(hwnd).as_bool()
            || (DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4).is_ok()
                && cloaked != 0)
            || hwnd == GetShellWindow()
            || IsIconic(hwnd).as_bool()
        {
            return None;
        }
        let mut class = [0u16; 128];
        GetClassNameW(hwnd, &mut class);
        if matches!(
            string(&class).as_str(),
            "WorkerW" | "Progman" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        ) {
            return None;
        }
        let mut rect = RECT::default();
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut rect as *mut _ as _,
            size_of::<RECT>() as u32,
        )
        .is_err()
        {
            GetWindowRect(hwnd, &mut rect).ok()?;
        }
        Some((rect, IsZoomed(hwnd).as_bool()))
    }
}

pub fn covering_windows() -> Vec<(RECT, bool)> {
    unsafe extern "system" fn collect(hwnd: HWND, data: LPARAM) -> BOOL {
        unsafe {
            if FindWindowExW(
                Some(hwnd),
                None,
                windows::core::w!("SHELLDLL_DefView"),
                None,
            )
            .is_ok()
            {
                return false.into();
            }
            if let Some(bounds) = window_bounds(hwnd) {
                (*(data.0 as *mut Vec<(RECT, bool)>)).push(bounds);
            }
        }
        true.into()
    }
    let mut windows = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM(&mut windows as *mut _ as isize));
    }
    windows
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coverage_is_evaluated_in_virtual_desktop_coordinates() {
        let left = RECT {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1080,
        };
        let right = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        assert!(covers(left, left));
        assert!(!covers(left, right));
        assert!(!covers(RECT { right: -1, ..left }, left));
    }
}
