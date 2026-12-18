use crate::{
    hotkey::Hotkey,
    native::{TRAY, wide},
    settings::Settings,
};
use std::{
    io,
    ptr::{null, null_mut},
};
use windows_sys::{
    Win32::{
        Foundation::*,
        System::{LibraryLoader::GetModuleHandleW, Registry::*},
        UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::w,
};

pub const WATCH: usize = 2;
pub const DIM: usize = 3;
pub const PAUSE: usize = 4;

fn copy<const N: usize>(out: &mut [u16; N], s: &str) {
    for (dst, c) in out[..N - 1].iter_mut().zip(s.encode_utf16()) {
        *dst = c;
    }
}

pub struct Tray {
    hwnd: HWND,
    added: bool,
    last: (usize, String),
    hotkey: Option<(i32, Hotkey)>,
}

impl Tray {
    pub fn new(hwnd: HWND) -> Self {
        Self {
            hwnd,
            added: false,
            last: Default::default(),
            hotkey: None,
        }
    }

    fn data(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            ..Default::default()
        }
    }

    pub fn status(&mut self, icon: usize, text: &str) {
        if self.added && self.last.0 == icon && self.last.1 == text {
            return;
        }
        let mut data = self.data();
        data.uFlags = NIF_ICON | NIF_TIP | NIF_MESSAGE;
        data.uCallbackMessage = TRAY;
        let name = if cfg!(feature = "gui") {
            "Game Focus Dimmer"
        } else {
            "Game Focus Dimmer Lite"
        };
        copy(&mut data.szTip, &format!("{name} · {text}"));
        unsafe {
            data.hIcon = LoadIconW(GetModuleHandleW(null()), icon as _);
            self.added =
                Shell_NotifyIconW(if self.added { NIM_MODIFY } else { NIM_ADD }, &data) != 0;
        }
        self.last = (icon, text.to_owned());
    }

    pub fn restore(&mut self) {
        self.added = false;
        let (icon, text) = self.last.clone();
        self.status(icon, &text);
    }

    pub fn notify(&self, text: &str) {
        let mut data = self.data();
        data.uFlags = NIF_INFO;
        data.dwInfoFlags = NIIF_INFO;
        copy(&mut data.szInfoTitle, "Game Focus Dimmer");
        copy(&mut data.szInfo, text);
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &data);
        }
    }

    pub fn bind(&mut self, s: &Settings) -> Result<(), String> {
        let new = s
            .hotkey_enabled
            .then(|| Hotkey::parse(&s.hotkey))
            .transpose()?;
        if self.hotkey.map(|(_, h)| h) == new {
            return Ok(());
        }
        // Reserve the new combination before releasing the working one.
        let id = if self.hotkey.is_some_and(|(id, _)| id == 1) {
            2
        } else {
            1
        };
        if let Some(key) = new
            && unsafe { RegisterHotKey(self.hwnd, id, key.modifiers | MOD_NOREPEAT, key.key) } == 0
        {
            return Err(format!(
                "Windows couldn’t register {}. Choose another shortcut or turn it off.",
                s.hotkey
            ));
        }
        if let Some((old, _)) = self.hotkey {
            unsafe {
                UnregisterHotKey(self.hwnd, old);
            }
        }
        self.hotkey = new.map(|key| (id, key));
        Ok(())
    }

    pub fn menu(&self, s: &Settings, snoozed: bool) -> Menu {
        Menu {
            status: self.last.1.clone(),
            enabled: s.enabled && !snoozed,
            shortcut: if self.hotkey.is_some() {
                s.hotkey.clone()
            } else {
                String::new()
            },
            level: s.dim_percent,
        }
    }
}

pub struct Menu {
    status: String,
    enabled: bool,
    shortcut: String,
    level: i32,
}

impl Menu {
    pub fn show(&self, last: Option<&str>) -> u32 {
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return 0;
            }
            let item = |id: usize, text: &str, flags: u32| {
                AppendMenuW(menu, flags, id, wide(&text.replace('&', "&&")).as_ptr());
            };
            let sep = || {
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
            };
            item(0, &self.status, MF_GRAYED);
            sep();
            if cfg!(feature = "gui") {
                item(1, "Open settings", 0);
                SetMenuDefaultItem(menu, 1, 0);
            }
            let toggle = if self.enabled {
                "Pause dimming"
            } else {
                "Resume dimming"
            };
            item(2, &format!("{toggle}\t{}", self.shortcut), 0);
            if !cfg!(feature = "gui") {
                SetMenuDefaultItem(menu, 2, 0);
            }
            if self.enabled {
                let snooze = CreatePopupMenu();
                for m in [15, 30, 60] {
                    AppendMenuW(snooze, 0, 100 + m, wide(&format!("{m} minutes")).as_ptr());
                }
                item(snooze as usize, "Pause for", MF_POPUP);
            }
            let levels = CreatePopupMenu();
            for level in [30, 40, 50, 60, 70, 80, 90, 95] {
                AppendMenuW(
                    levels,
                    if level == self.level { MF_CHECKED } else { 0 },
                    level as usize,
                    wide(&format!("{level}%")).as_ptr(),
                );
            }
            item(
                levels as usize,
                &format!("Dim strength  ·  {}%", self.level),
                MF_POPUP,
            );
            if cfg!(feature = "gui")
                && let Some(name) = last
            {
                item(3, &format!("Edit rule for {name}"), 0);
            }
            item(4, "Preview for 5 seconds", 0);
            sep();
            item(
                5,
                "Start with Windows",
                if startup() { MF_CHECKED } else { 0 },
            );
            let more = if cfg!(feature = "gui") {
                menu
            } else {
                CreatePopupMenu()
            };
            AppendMenuW(more, 0, 6, w!("Open settings folder"));
            AppendMenuW(more, 0, 7, w!("Reload settings"));
            AppendMenuW(more, 0, 8, w!("Check for updates"));
            if more != menu {
                item(more as usize, "More", MF_POPUP);
            }
            sep();
            item(9, "Quit Game Focus Dimmer", 0);
            let mut point = POINT::default();
            GetCursorPos(&mut point);
            let owner = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                w!("STATIC"),
                null(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            if owner.is_null() {
                DestroyMenu(menu);
                return 0;
            }
            SetForegroundWindow(owner);
            let id = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
                point.x,
                point.y,
                0,
                owner,
                null(),
            );
            DestroyWindow(owner);
            DestroyMenu(menu);
            id as u32
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            if let Some((id, _)) = self.hotkey {
                UnregisterHotKey(self.hwnd, id);
            }
            if self.added {
                Shell_NotifyIconW(NIM_DELETE, &self.data());
            }
        }
    }
}

const RUN: *const u16 = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const APP: *const u16 = w!("GameFocusDimmer");

pub fn startup() -> bool {
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN,
            APP,
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            null_mut(),
        ) == ERROR_SUCCESS
    }
}

pub fn set_startup(enable: bool) -> io::Result<()> {
    let code = unsafe {
        if enable {
            let cmd = wide(&format!(
                "\"{}\" --tray",
                std::env::current_exe()?.display()
            ));
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN,
                APP,
                REG_SZ,
                cmd.as_ptr().cast(),
                (cmd.len() * 2) as u32,
            )
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, APP)
        }
    };
    if code == ERROR_SUCCESS || (!enable && code == ERROR_FILE_NOT_FOUND) {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(code as i32))
    }
}
