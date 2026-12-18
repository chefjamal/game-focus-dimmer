//! Small Win32 boundary. All windows and hooks live on the tray thread.
use crate::{
    engine::{Bounds, Display, Fade, Focus},
    settings::{Settings, process_name},
};
use std::{
    io,
    ptr::{null, null_mut},
    time::Instant,
};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{Diagnostics::ToolHelp::*, LibraryLoader::GetModuleHandleW, Threading::*},
        UI::{Accessibility::*, WindowsAndMessaging::*},
    },
    core::w,
};

pub const WAKE: u32 = WM_APP + 1;
pub const CHANGED: u32 = WM_APP + 2;
pub const SHOW: u32 = WM_APP + 3;
pub const TRAY: u32 = WM_APP + 4;
pub const REFRESH: u32 = WM_APP + 5;
pub const EXPLORER: u32 = WM_APP + 6;
pub const EXIT: u32 = WM_APP + 7;
pub const TRAY_EVENT: u32 = WM_APP + 8;
const HOST: *const u16 = w!("GameFocusDimmer.Rust.Tray");
const SHADE: *const u16 = w!("GameFocusDimmer.Rust.Shade");

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn string(buffer: &[u16]) -> String {
    String::from_utf16_lossy(&buffer[..buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len())])
}

pub fn alert(text: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(text).as_ptr(),
            w!("Game Focus Dimmer"),
            MB_OK | MB_ICONWARNING,
        );
    }
}

pub struct OwnedHandle(pub HANDLE);
impl Drop for OwnedHandle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

pub fn instance(quiet: bool, quit: bool) -> io::Result<Option<OwnedHandle>> {
    unsafe {
        let handle = CreateMutexW(null(), 0, w!("Local\\GameFocusDimmer.Singleton"));
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        let exists = GetLastError() == ERROR_ALREADY_EXISTS;
        let guard = OwnedHandle(handle);
        if exists || quit {
            if exists && (!quiet || quit) {
                let hwnd = FindWindowW(HOST, null());
                if !hwnd.is_null() {
                    let mut pid = 0;
                    GetWindowThreadProcessId(hwnd, &mut pid);
                    AllowSetForegroundWindow(pid);
                    PostMessageW(hwnd, if quit { EXIT } else { SHOW }, 0, 0);
                } else if !quit {
                    alert(
                        "Game Focus Dimmer is already running. Check the notification area for its icon.",
                    );
                }
            }
            return Ok(None);
        }
        Ok(Some(guard))
    }
}

fn taskbar_created() -> u32 {
    static MESSAGE: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *MESSAGE.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}

// Broadcast messages may be delivered synchronously, including inside shell calls.
// Queue work so none of these callbacks need mutable access to the controller.
unsafe extern "system" fn host_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let event = match msg {
        // Explorer can send the callback directly to this procedure. Forward
        // both sent and dispatched callbacks once, outside the shell call.
        TRAY => {
            unsafe {
                PostMessageW(hwnd, TRAY_EVENT, w, l);
            }
            return 0;
        }
        WM_DISPLAYCHANGE | WM_POWERBROADCAST | WM_DEVICECHANGE => REFRESH,
        WM_CLOSE => EXIT,
        m if m != 0 && m == taskbar_created() => EXPLORER,
        _ => return unsafe { DefWindowProcW(hwnd, msg, w, l) },
    };
    unsafe {
        PostMessageW(hwnd, event, 0, 0);
    }
    0
}

unsafe extern "system" fn foreground(
    _: HWINEVENTHOOK,
    _: u32,
    _: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    // Out-of-context events are dispatched on the installing thread.
    unsafe {
        PostThreadMessageW(GetCurrentThreadId(), CHANGED, 0, 0);
    }
}

pub struct Host {
    pub hwnd: HWND,
    hook: HWINEVENTHOOK,
}

impl Host {
    pub fn new() -> io::Result<Self> {
        unsafe {
            let instance = GetModuleHandleW(null());
            let host = WNDCLASSW {
                lpfnWndProc: Some(host_proc),
                hInstance: instance,
                lpszClassName: HOST,
                ..Default::default()
            };
            let shade = WNDCLASSW {
                lpfnWndProc: Some(DefWindowProcW),
                hInstance: instance,
                lpszClassName: SHADE,
                hbrBackground: GetStockObject(BLACK_BRUSH) as _,
                ..Default::default()
            };
            for class in [&host, &shade] {
                if RegisterClassW(class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                    return Err(io::Error::last_os_error());
                }
            }
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                HOST,
                HOST,
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            if hwnd.is_null() {
                return Err(io::Error::last_os_error());
            }
            let hook = SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                null_mut(),
                Some(foreground),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            );
            Ok(Self { hwnd, hook })
        }
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        unsafe {
            if !self.hook.is_null() {
                UnhookWinEvent(self.hook);
            }
            DestroyWindow(self.hwnd);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_clicks_reach_the_controller_once_for_both_delivery_paths() {
        let host = Host::new().unwrap();
        unsafe {
            let mut msg = MSG::default();
            for direct in [true, false] {
                if direct {
                    SendMessageW(host.hwnd, TRAY, 1, WM_RBUTTONUP as isize);
                } else {
                    assert_ne!(PostMessageW(host.hwnd, TRAY, 1, WM_CONTEXTMENU as isize), 0);
                    assert_ne!(PeekMessageW(&mut msg, host.hwnd, TRAY, TRAY, PM_REMOVE), 0);
                    DispatchMessageW(&msg);
                }
                assert_ne!(
                    PeekMessageW(&mut msg, host.hwnd, TRAY_EVENT, TRAY_EVENT, PM_REMOVE),
                    0
                );
                assert_eq!(msg.wParam, 1);
                assert_eq!(
                    msg.lParam as u32,
                    if direct { WM_RBUTTONUP } else { WM_CONTEXTMENU }
                );
                assert_eq!(
                    PeekMessageW(&mut msg, host.hwnd, TRAY_EVENT, TRAY_EVENT, PM_REMOVE),
                    0
                );
            }
        }
    }
}

impl From<RECT> for Bounds {
    fn from(r: RECT) -> Self {
        Self {
            left: r.left,
            top: r.top,
            right: r.right,
            bottom: r.bottom,
        }
    }
}

pub fn displays() -> Vec<Display> {
    unsafe extern "system" fn collect(m: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> i32 {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        // EnumDisplayMonitors invokes this synchronously with our stack-owned Vec.
        if unsafe { GetMonitorInfoW(m, &mut info.monitorInfo) } != 0 {
            let screens = unsafe { &mut *(data as *mut Vec<Display>) };
            screens.push(Display {
                device: string(&info.szDevice),
                bounds: info.monitorInfo.rcMonitor.into(),
                primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
            });
        }
        1
    }
    let mut list: Vec<Display> = Vec::new();
    unsafe {
        EnumDisplayMonitors(
            null_mut(),
            null(),
            Some(collect),
            (&mut list as *mut Vec<Display>) as isize,
        );
    }
    list.sort_by_key(|s| (s.bounds.left, s.bounds.top));
    list
}

pub fn pointer(displays: &[Display]) -> Option<usize> {
    let mut p = POINT::default();
    if unsafe { GetCursorPos(&mut p) } == 0 {
        return None;
    }
    displays.iter().position(|d| {
        (d.bounds.left..d.bounds.right).contains(&p.x)
            && (d.bounds.top..d.bounds.bottom).contains(&p.y)
    })
}

pub fn running(names: &[String]) -> Option<String> {
    if names.is_empty() {
        return None;
    }
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return None;
        }
        let snapshot = OwnedHandle(snapshot);
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut ok = Process32FirstW(snapshot.0, &mut entry);
        while ok != 0 {
            let name = process_name(&string(&entry.szExeFile));
            if names.contains(&name) {
                return Some(name);
            }
            ok = Process32NextW(snapshot.0, &mut entry);
        }
        None
    }
}

fn image_name(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let h = OwnedHandle(h);
        let mut buffer = vec![0u16; 32768];
        let mut len = buffer.len() as u32;
        if QueryFullProcessImageNameW(h.0, 0, buffer.as_mut_ptr(), &mut len) == 0 {
            return None;
        }
        Some(process_name(&String::from_utf16_lossy(
            &buffer[..len as usize],
        )))
    }
}

#[derive(Default)]
pub struct Detector {
    cached: Option<(HWND, u32, String)>,
}

impl Detector {
    pub fn sample(
        &mut self,
        displays: &[Display],
        s: &Settings,
        panel: Option<u32>,
    ) -> Option<(Focus, i32)> {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.is_null()
                || hwnd == GetDesktopWindow()
                || hwnd == GetShellWindow()
                || IsWindowVisible(hwnd) == 0
                || IsIconic(hwnd) != 0
            {
                return None;
            }
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == 0 || pid == GetCurrentProcessId() || Some(pid) == panel {
                return None;
            }
            let mut rect = RECT::default();
            // The visible frame excludes invisible resize margins on maximized windows.
            if DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS as u32,
                (&mut rect as *mut RECT).cast(),
                size_of::<RECT>() as u32,
            ) < 0
                && GetWindowRect(hwnd, &mut rect) == 0
            {
                return None;
            }
            let (display, coverage) = displays
                .iter()
                .enumerate()
                .map(|(i, d)| (i, d.bounds.coverage(rect.into())))
                .max_by_key(|(_, coverage)| *coverage)?;
            if coverage < s.fullscreen_coverage_percent
                || (!s.any_display && !displays[display].primary)
            {
                return None;
            }
            if self
                .cached
                .as_ref()
                .is_none_or(|(w, id, _)| *w != hwnd || *id != pid)
            {
                let mut class = [0; 128];
                GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
                if matches!(
                    string(&class).as_str(),
                    "Progman"
                        | "WorkerW"
                        | "Shell_TrayWnd"
                        | "Shell_SecondaryTrayWnd"
                        | "XamlExplorerHostIslandWindow"
                        | "Windows.UI.Core.CoreWindow"
                        | "Xaml_WindowedPopupClass"
                ) {
                    return None;
                }
                self.cached = Some((hwnd, pid, image_name(pid)?));
            }
            let name = self.cached.as_ref()?.2.clone();
            Some((Focus { name, display }, coverage))
        }
    }
}

pub struct Overlay {
    hwnd: HWND,
    fade: Fade,
    alpha: u8,
}

impl Overlay {
    pub fn new(bounds: Bounds, now: Instant) -> io::Result<Self> {
        unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_TOPMOST
                    | WS_EX_TOOLWINDOW
                    | WS_EX_NOACTIVATE,
                SHADE,
                null(),
                WS_POPUP | WS_DISABLED,
                bounds.left,
                bounds.top,
                bounds.width(),
                bounds.height(),
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            if hwnd.is_null() {
                return Err(io::Error::last_os_error());
            }
            let overlay = Self {
                hwnd,
                fade: Fade::clear(now),
                alpha: 0,
            };
            if SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA) == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(overlay)
        }
    }

    pub fn set(&mut self, percent: i32, ms: i32, now: Instant) {
        self.fade.set(percent, ms, now);
    }

    pub fn frame(&mut self, now: Instant) -> bool {
        let alpha = self.fade.value(now);
        if self.alpha != alpha {
            unsafe {
                if alpha == 0 {
                    ShowWindow(self.hwnd, SW_HIDE);
                } else if SetLayeredWindowAttributes(self.hwnd, 0, alpha, LWA_ALPHA) != 0
                    && self.alpha == 0
                {
                    SetWindowPos(
                        self.hwnd,
                        HWND_TOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
                    );
                }
            }
            self.alpha = alpha;
        }
        self.fade.running(now)
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.hwnd);
        }
    }
}
