//! Opt-in interactive integration test. Run on a two-screen Windows desktop
//! with Game Focus Dimmer closed. Uses a disposable profile and a borderless
//! test window, and checks the actual layered window created by the release.
#![cfg(windows)]

use std::{
    fs,
    process::{Child, Command},
    ptr::{null, null_mut},
    thread,
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
    core::w,
};

struct TestApp(Child);
impl Drop for TestApp {
    fn drop(&mut self) {
        unsafe {
            let hwnd = FindWindowW(w!("GameFocusDimmer.Rust.Tray"), null());
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == self.0.id() {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
        }
        for _ in 0..50 {
            if self.0.try_wait().ok().flatten().is_some() {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct TestWindow(HWND);
impl Drop for TestWindow {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.0);
        }
    }
}

fn wait_for(mut condition: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(2);
    while Instant::now() < end {
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&msg);
            }
        }
        if condition() {
            return true;
        }
        thread::sleep(Duration::from_millis(16));
    }
    false
}

#[test]
#[ignore = "Briefly opens a fullscreen test window on a two-monitor desktop"]
fn fullscreen_dims_the_other_display_without_stealing_focus() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        assert_eq!(GetSystemMetrics(SM_CMONITORS), 2, "test needs two displays");
        assert!(
            FindWindowW(w!("GameFocusDimmer.Rust.Tray"), null()).is_null(),
            "exit the running app first"
        );
        let profile = std::env::current_dir()
            .unwrap()
            .join(format!("target/desktop-test-{}", std::process::id()));
        let folder = profile.join("GameFocusDimmer");
        fs::create_dir_all(&folder).unwrap();
        let exe = std::env::current_exe().unwrap();
        let name = exe.file_stem().unwrap().to_string_lossy();
        let cfg = serde_json::json!({
            "Enabled":true, "HotkeyEnabled":false,"ShowNotifications":false,
            "TriggerDelayMs":100,"ReleaseDelayMs":100,"FadeDurationMs":100,
            "PollIntervalMs":200,"Mode":"allowlist","PauseWhenAutoPauseAppsRunning":false,
            "AppRules":[{"ProcessName":name,"Action":"AlwaysDim","DimPercent":42}]
        });
        fs::write(folder.join("settings.json"), cfg.to_string()).unwrap();
        let mut launch = Command::new(env!("CARGO_BIN_EXE_GameFocusDimmer"));
        launch.env("APPDATA", profile);
        // Lite must start without a settings window even with no arguments.
        if cfg!(feature = "gui") {
            launch.arg("--tray");
        }
        let app = TestApp(launch.spawn().unwrap());
        assert!(
            wait_for(|| {
                let host = FindWindowW(w!("GameFocusDimmer.Rust.Tray"), null());
                let mut pid = 0;
                GetWindowThreadProcessId(host, &mut pid);
                pid == app.0.id()
            }),
            "test tray failed to start"
        );
        // Simulate Explorer's synchronous right-click notification, then check
        // the actual native popup belongs to our test process before closing it.
        let host = FindWindowW(w!("GameFocusDimmer.Rust.Tray"), null());
        SendMessageW(host, WM_APP + 4, 1, WM_RBUTTONUP as isize);
        let mut owner = null_mut();
        assert!(
            wait_for(|| {
                let mut popup = null_mut();
                loop {
                    popup = FindWindowExW(null_mut(), popup, w!("#32768"), null());
                    if popup.is_null() {
                        return false;
                    }
                    let mut pid = 0;
                    let tid = GetWindowThreadProcessId(popup, &mut pid);
                    if pid != app.0.id() || IsWindowVisible(popup) == 0 {
                        continue;
                    }
                    let mut info = GUITHREADINFO {
                        cbSize: size_of::<GUITHREADINFO>() as u32,
                        ..Default::default()
                    };
                    if GetGUIThreadInfo(tid, &mut info) != 0 && !info.hwndMenuOwner.is_null() {
                        owner = info.hwndMenuOwner;
                        return true;
                    }
                }
            }),
            "right-click did not open a visible native tray menu"
        );
        PostMessageW(owner, WM_CANCELMODE, 0, 0);
        assert!(
            wait_for(|| IsWindow(owner) == 0),
            "tray menu did not dismiss"
        );
        println!("Verified native tray popup and dismissal");
        let instance = GetModuleHandleW(null());
        let class = w!("GameFocusDimmer.Test.Fullscreen");
        assert_ne!(
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(DefWindowProcW),
                hInstance: instance,
                lpszClassName: class,
                hbrBackground: GetStockObject(DKGRAY_BRUSH) as _,
                ..Default::default()
            }),
            0
        );
        let window = TestWindow(CreateWindowExW(
            0,
            class,
            w!("Game Focus Dimmer test"),
            WS_POPUP,
            0,
            0,
            GetSystemMetrics(SM_CXSCREEN),
            GetSystemMetrics(SM_CYSCREEN),
            null_mut(),
            null_mut(),
            instance,
            null(),
        ));
        assert!(!window.0.is_null());
        ShowWindow(window.0, SW_SHOW);
        SetForegroundWindow(window.0);
        assert!(
            wait_for(|| GetForegroundWindow() == window.0),
            "the test window needs foreground focus"
        );
        let shade = || FindWindowW(w!("GameFocusDimmer.Rust.Shade"), null());
        assert!(
            wait_for(|| {
                let hwnd = shade();
                let mut alpha = 0;
                !hwnd.is_null()
                    && IsWindowVisible(hwnd) != 0
                    && GetLayeredWindowAttributes(hwnd, null_mut(), &mut alpha, null_mut()) != 0
                    && alpha == 107
            }),
            "expected a 42% overlay"
        );
        assert_eq!(GetForegroundWindow(), window.0);
        let overlay = shade();
        let mut pid = 0;
        GetWindowThreadProcessId(overlay, &mut pid);
        assert_eq!(pid, app.0.id());
        let style = GetWindowLongW(overlay, GWL_EXSTYLE) as u32;
        let required =
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW;
        assert_eq!(style & required, required);
        let mut bounds = RECT::default();
        assert_ne!(GetWindowRect(overlay, &mut bounds), 0);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        assert_ne!(
            GetMonitorInfoW(MonitorFromWindow(overlay, MONITOR_DEFAULTTONULL), &mut info),
            0
        );
        assert_eq!(info.dwFlags & MONITORINFOF_PRIMARY, 0);
        let coords = |r: RECT| (r.left, r.top, r.right, r.bottom);
        assert_eq!(coords(bounds), coords(info.rcMonitor));
        println!(
            "Verified alpha 107, foreground retained, secondary bounds {:?}",
            coords(bounds)
        );
        drop(window);
        assert!(
            wait_for(|| IsWindowVisible(overlay) == 0),
            "overlay should clear after fullscreen exits"
        );
        drop(app);
    }
}
