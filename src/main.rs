#![cfg_attr(windows, windows_subsystem = "windows")]

mod engine;
mod hotkey;
mod settings;

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod native;
#[cfg(all(windows, feature = "gui"))]
mod panel;
#[cfg(windows)]
mod shell;
#[cfg(all(windows, feature = "gui"))]
mod ui;
#[cfg(windows)]
mod update;

#[cfg(windows)]
fn main() {
    use windows_sys::Win32::UI::HiDpi::*;
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    #[cfg(feature = "gui")]
    if std::env::args_os()
        .nth(1)
        .is_some_and(|a| a == "--settings-window")
    {
        if let Err(e) = panel::window() {
            native::alert(&e);
        }
        return;
    }
    let quiet = std::env::args_os().any(|a| a == "--tray");
    let quit = std::env::args_os().any(|a| a == "--quit");
    let _instance = match native::instance(quiet, quit) {
        Ok(Some(guard)) => guard,
        Ok(None) => return,
        Err(e) => return native::alert(&e.to_string()),
    };
    if let Err(e) = app::run(quiet) {
        native::alert(&e);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Game Focus Dimmer requires Windows.");
}
