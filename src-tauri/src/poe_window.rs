use serde::{Deserialize, Serialize};

pub const POE_PROCESS_NAMES: [&str; 3] = [
    "PathOfExileSteam.exe",
    "PathOfExile.exe",
    "PathOfExile_KG.exe",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WindowBounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PoeWindowState {
    pub running: bool,
    pub focused: bool,
    pub process_name: Option<String>,
    pub window_title: Option<String>,
    pub bounds: Option<WindowBounds>,
}

pub fn is_poe_process_name(name: &str) -> bool {
    let file = name.rsplit(['\\', '/']).next().unwrap_or(name);
    POE_PROCESS_NAMES
        .iter()
        .any(|candidate| candidate.eq_ignore_ascii_case(file))
}

pub fn is_poe2_window_title(title: &str) -> bool {
    let normalized: String = title
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase();
    normalized == "path of exile 2"
}

#[cfg(windows)]
pub fn query_poe_window_state() -> PoeWindowState {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::{CloseHandle, MAX_PATH, POINT, RECT};
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GetClientRect, GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId,
    };

    unsafe {
        let fg_hwnd = GetForegroundWindow();
        if let Some(state) = inspect_hwnd(fg_hwnd, true) {
            return state;
        }

        // Fallback: check if a PoE 2 window exists in background
        let title_wide: Vec<u16> = "Path of Exile 2\0".encode_utf16().collect();
        if let Ok(found) = FindWindowW(None, windows::core::PCWSTR(title_wide.as_ptr())) {
            if !found.0.is_null() {
                if let Some(mut state) = inspect_hwnd(found, false) {
                    state.focused = found == fg_hwnd;
                    return state;
                }
            }
        }
    }

    return PoeWindowState::default();

    #[allow(clippy::too_many_lines)]
    unsafe fn inspect_hwnd(
        hwnd: windows::Win32::Foundation::HWND,
        is_foreground: bool,
    ) -> Option<PoeWindowState> {
        if hwnd.0.is_null() {
            return None;
        }
        let mut title_buf = [0u16; 256];
        let len = GetWindowTextW(hwnd, &mut title_buf);
        if len <= 0 {
            return None;
        }
        let title = String::from_utf16_lossy(&title_buf[..len as usize]);
        if !is_poe2_window_title(&title) {
            return None;
        }

        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return None;
        }

        let proc_name = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)
            .ok()
            .and_then(|handle| {
                let mut path_buf = [0u16; MAX_PATH as usize];
                let mut size = path_buf.len() as u32;
                let ok = QueryFullProcessImageNameW(
                    handle,
                    PROCESS_NAME_WIN32,
                    PWSTR(path_buf.as_mut_ptr()),
                    &mut size,
                )
                .is_ok();
                let _ = CloseHandle(handle);
                if ok && size > 0 {
                    Some(String::from_utf16_lossy(&path_buf[..size as usize]))
                } else {
                    None
                }
            });

        if let Some(ref p) = proc_name {
            if !is_poe_process_name(p) {
                return None;
            }
        }

        let mut client = RECT::default();
        let mut origin = POINT::default();
        let bounds = if GetClientRect(hwnd, &mut client).is_ok()
            && ClientToScreen(hwnd, &mut origin).as_bool()
        {
            let w = (client.right - client.left).max(1);
            let h = (client.bottom - client.top).max(1);
            Some(WindowBounds {
                x: origin.x,
                y: origin.y,
                width: w,
                height: h,
            })
        } else {
            None
        };

        Some(PoeWindowState {
            running: true,
            focused: is_foreground,
            process_name: proc_name.map(|p| {
                p.rsplit(['\\', '/'])
                    .next()
                    .unwrap_or(&p)
                    .to_string()
            }),
            window_title: Some(title),
            bounds,
        })
    }
}

#[cfg(not(windows))]
pub fn query_poe_window_state() -> PoeWindowState {
    PoeWindowState::default()
}

#[cfg(windows)]
pub fn apply_overlay_window_flags(hwnd_raw: isize, click_through: bool) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongW, SetWindowDisplayAffinity, SetWindowLongW, GWL_EXSTYLE,
        WDA_EXCLUDEFROMCAPTURE, WS_EX_LAYERED, WS_EX_TRANSPARENT,
    };

    let hwnd = HWND(hwnd_raw as *mut std::ffi::c_void);
    unsafe {
        let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
        let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE);
        let mut next = ex_style | (WS_EX_LAYERED.0 as i32);
        if click_through {
            next |= WS_EX_TRANSPARENT.0 as i32;
        } else {
            next &= !(WS_EX_TRANSPARENT.0 as i32);
        }
        if next != ex_style {
            SetWindowLongW(hwnd, GWL_EXSTYLE, next);
        }
    }
}

#[cfg(not(windows))]
pub fn apply_overlay_window_flags(_hwnd_raw: isize, _click_through: bool) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_known_poe2_process_and_title() {
        assert!(is_poe_process_name(
            r"C:\Program Files\Steam\PathOfExileSteam.exe"
        ));
        assert!(is_poe_process_name("pathofexile_kg.exe"));
        assert!(!is_poe_process_name("notepad.exe"));

        assert!(is_poe2_window_title("Path of Exile 2"));
        assert!(is_poe2_window_title("  path of   exile 2 "));
        assert!(!is_poe2_window_title("Path of Exile"));
    }
}
