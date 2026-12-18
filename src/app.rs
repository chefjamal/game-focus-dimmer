use crate::{
    engine::{self, Display, Focus, Gate},
    native::{self, Detector, Host, Overlay},
    settings::Settings,
    shell::{self, DIM, PAUSE, Tray, WATCH},
    update,
};
use std::{
    fs,
    path::PathBuf,
    ptr::null_mut,
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant, SystemTime},
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
#[cfg(feature = "gui")]
use {crate::panel::Link, std::collections::HashSet};

const SAMPLE: usize = 1;
const ANIMATE: usize = 2;
const POINTER: usize = 3;

#[derive(serde::Serialize, serde::Deserialize)]
pub enum Command {
    #[cfg(feature = "gui")]
    Apply(Box<Settings>),
    Toggle,
    Snooze(u64),
    Preview(Option<Box<Settings>>),
    Startup(bool),
    Folder,
    Check,
    Checked(Option<String>, bool),
    #[serde(skip)]
    Menu(u32, Option<String>),
    #[cfg(feature = "gui")]
    Closed,
    Quit,
}

#[derive(Clone)]
struct SenderToTray {
    hwnd: usize,
    tx: Sender<Command>,
}
impl SenderToTray {
    fn post(&self, cmd: Command) {
        if self.tx.send(cmd).is_ok() {
            unsafe {
                PostMessageW(self.hwnd as _, native::WAKE, 0, 0);
            }
        }
    }
}

#[cfg(feature = "gui")]
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct View {
    #[serde(skip)]
    pub ctx: Option<eframe::egui::Context>,
    pub focus: bool,
    pub settings: Settings,
    pub screens: Vec<Display>,
    pub status: String,
    pub last: Option<(String, i32)>,
    pub preview: bool,
    pub snoozed: bool,
    pub startup: bool,
    pub edit: Option<String>,
    pub message: Option<String>,
    pub revision: u64,
}

struct App {
    tray: Tray,
    host: Host,
    settings: Settings,
    path: PathBuf,
    invalid_file: bool,
    sender: SenderToTray,
    commands: Receiver<Command>,
    #[cfg(feature = "gui")]
    panel: Option<Link>,
    detector: Detector,
    screens: Vec<Display>,
    overlays: Vec<Option<Overlay>>,
    gate: Gate,
    status: String,
    last: Option<(String, i32)>,
    #[cfg(feature = "gui")]
    prompted: HashSet<String>,
    proposal: Option<(String, Instant)>,
    prompt: Option<String>,
    preview: Option<(Instant, Box<Settings>)>,
    snooze: Option<Instant>,
    recorder: Option<String>,
    scan_after: Option<Instant>,
    checking: bool,
    menu_open: bool,
    animating: bool,
    tracking: bool,
    quit: bool,
}

pub fn run(quiet: bool) -> Result<(), String> {
    let host = Host::new().map_err(|e| e.to_string())?;
    let path = PathBuf::from(std::env::var_os("APPDATA").ok_or("Missing APPDATA folder.")?)
        .join("GameFocusDimmer")
        .join("settings.json");
    let (settings, error) = match Settings::load(&path) {
        Ok(s) => (s, None),
        Err(e) if path.exists() => (
            Settings {
                enabled: false,
                ..Settings::default()
            },
            Some(format!(
                "Couldn't read settings ({e}). Dimming is paused. Saving will back up the original."
            )),
        ),
        Err(_) => {
            let settings = Settings::default();
            let error = settings.save(&path).err().map(|e| e.to_string());
            (settings, error)
        }
    };
    let (tx, commands) = mpsc::channel();
    let sender = SenderToTray {
        hwnd: host.hwnd as usize,
        tx,
    };
    let mut app = App {
        tray: Tray::new(host.hwnd),
        host,
        settings,
        path,
        invalid_file: error.is_some(),
        sender,
        commands,
        #[cfg(feature = "gui")]
        panel: None,
        detector: Detector::default(),
        screens: vec![],
        overlays: vec![],
        gate: Gate::default(),
        status: String::new(),
        last: None,
        #[cfg(feature = "gui")]
        prompted: HashSet::new(),
        proposal: None,
        prompt: None,
        preview: None,
        snooze: None,
        recorder: None,
        scan_after: None,
        checking: false,
        menu_open: false,
        animating: false,
        tracking: false,
        quit: false,
    };
    let shortcut_error = app.tray.bind(&app.settings).err();
    app.refresh();
    if cfg!(feature = "gui") && (!quiet || error.is_some() || shortcut_error.is_some()) {
        app.show(None);
    }
    if let Some(error) = error.or(shortcut_error) {
        app.message(error);
    }
    if app.settings.check_for_updates && app.update_due() {
        app.check(false);
    }
    let mut msg = MSG::default();
    while !app.quit && unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) } > 0 {
        if msg.hwnd == app.host.hwnd || msg.hwnd.is_null() {
            match msg.message {
                native::EXIT => break,
                native::SHOW => app.show(None),
                native::WAKE => {
                    while let Ok(cmd) = app.commands.try_recv() {
                        app.command(cmd);
                    }
                }
                native::REFRESH => app.refresh(),
                native::EXPLORER => app.tray.restore(),
                native::CHANGED => {
                    if app.settings.enabled && app.snooze.is_none() && app.preview.is_none() {
                        app.sample();
                    }
                }
                native::TRAY_EVENT => app.tray_event(msg.lParam as u32 & 0xffff),
                WM_HOTKEY => app.command(Command::Toggle),
                WM_TIMER => match msg.wParam {
                    SAMPLE => app.sample(),
                    ANIMATE => app.frame(Instant::now()),
                    POINTER => app.render(Instant::now(), false),
                    _ => {}
                },
                _ => unsafe {
                    DispatchMessageW(&msg);
                },
            }
        } else {
            unsafe {
                DispatchMessageW(&msg);
            }
        }
    }
    app.overlays.clear();
    Ok(())
}

impl App {
    #[cfg(not(feature = "gui"))]
    fn show(&mut self, _: Option<String>) {
        self.tray_event(WM_RBUTTONUP);
    }

    #[cfg(feature = "gui")]
    fn show(&mut self, edit: Option<String>) {
        if let Some(panel) = &mut self.panel {
            unsafe {
                AllowSetForegroundWindow(panel.pid);
            }
            panel.change(|v| {
                v.focus = true;
                if edit.is_some() {
                    v.edit = edit;
                }
            });
            return;
        }
        let view = View {
            ctx: None,
            focus: false,
            settings: self.settings.clone(),
            screens: self.screens.clone(),
            status: self.status.clone(),
            last: self.last.clone(),
            preview: self.preview.is_some(),
            snoozed: self.snooze.is_some(),
            startup: shell::startup(),
            edit,
            message: None,
            revision: 0,
        };
        let sender = self.sender.clone();
        match Link::launch(view, move |cmd| sender.post(cmd)) {
            Ok(panel) => self.panel = Some(panel),
            Err(e) => native::alert(&format!("Couldn't open settings. {e}")),
        }
    }

    fn message(&mut self, text: String) {
        #[cfg(feature = "gui")]
        if let Some(p) = &mut self.panel {
            p.change(|v| v.message = Some(text));
            return;
        }
        self.prompt = None;
        self.tray.notify(&text);
    }

    fn notify(&mut self, text: &str) {
        self.prompt = None;
        if self.settings.show_notifications {
            self.tray.notify(text);
        }
    }

    fn refresh(&mut self) {
        self.overlays.clear();
        self.screens = native::displays();
        self.overlays.resize_with(self.screens.len(), || None);
        self.gate = Gate::default();
        self.preview = None;
        self.detector = Detector::default();
        #[cfg(feature = "gui")]
        if let Some(panel) = &mut self.panel {
            panel.change(|v| v.screens = self.screens.clone());
        }
        self.sample();
    }

    fn commit(&mut self, mut next: Settings) -> Result<(), String> {
        next.normalize();
        self.tray.bind(&next)?;
        if let Err(e) = self.save(&next) {
            let _ = self.tray.bind(&self.settings);
            return Err(format!("Couldn't save settings. {e}"));
        }
        self.invalid_file = false;
        if self.gate.active.as_ref().is_some_and(|f| {
            !next.allows(&f.name) || (!next.any_display && !self.screens[f.display].primary)
        }) {
            self.gate = Gate::default();
        }
        self.settings = next;
        self.preview = None;
        self.scan_after = None;
        if !self.settings.enabled {
            self.snooze = None;
        }
        #[cfg(feature = "gui")]
        if let Some(panel) = &mut self.panel {
            panel.change(|v| {
                v.settings = self.settings.clone();
                v.revision += 1;
            });
        }
        self.sample();
        Ok(())
    }

    fn save(&self, s: &Settings) -> std::io::Result<()> {
        if self.invalid_file && self.path.exists() {
            let stamp = SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis();
            fs::copy(&self.path, self.path.with_extension(format!("{stamp}.bak")))?;
        }
        s.save(&self.path)
    }

    fn command(&mut self, cmd: Command) {
        match cmd {
            Command::Menu(id, last) => {
                self.menu_open = false;
                self.selection(id, last);
            }
            Command::Quit => self.quit = true,
            #[cfg(feature = "gui")]
            Command::Closed => {
                self.panel = None;
                self.preview = None;
                self.sample();
            }
            #[cfg(feature = "gui")]
            Command::Apply(s) => match self.commit(*s) {
                Ok(()) => self.message("Changes saved".into()),
                Err(e) => self.message(e),
            },
            Command::Toggle => {
                if self.snooze.take().is_some() || self.preview.is_some() {
                    self.preview = None;
                    self.sample();
                    return;
                }
                let mut s = self.settings.clone();
                s.enabled = !s.enabled;
                if let Err(e) = self.commit(s) {
                    self.message(e);
                } else {
                    self.notify(if self.settings.enabled {
                        "Dimming enabled"
                    } else {
                        "Dimming paused"
                    });
                }
            }
            Command::Snooze(minutes) => {
                self.preview = None;
                self.snooze = Some(Instant::now() + Duration::from_secs(minutes * 60));
                self.sample();
            }
            Command::Preview(s) => {
                self.preview = s.map(|s| (Instant::now() + Duration::from_secs(5), s));
                self.sample();
            }
            Command::Startup(enable) => {
                if let Err(e) = shell::set_startup(enable) {
                    self.message(format!("Couldn’t change startup. {e}"));
                }
                #[cfg(feature = "gui")]
                if let Some(panel) = &mut self.panel {
                    panel.change(|v| v.startup = shell::startup());
                }
            }
            Command::Folder => {
                let folder = self.path.parent().unwrap();
                if let Err(e) = fs::create_dir_all(folder).and_then(|_| {
                    std::process::Command::new("explorer.exe")
                        .arg(folder)
                        .spawn()
                }) {
                    self.message(e.to_string());
                }
            }
            Command::Check => self.check(true),
            Command::Checked(tag, manual) => {
                self.checking = false;
                let Some(tag) = tag else {
                    if manual {
                        self.message("Couldn’t reach GitHub or read the latest release.".into());
                    }
                    return;
                };
                let _ = fs::write(self.path.with_file_name("last-check"), &tag);
                if update::newer(&tag) {
                    if manual {
                        self.message(format!("Release {tag} is available on GitHub."));
                    } else {
                        self.notify(&format!("Release {tag} is available on GitHub."));
                    }
                } else if manual {
                    self.message("You’re up to date.".into());
                }
            }
        }
    }

    fn update_due(&self) -> bool {
        fs::metadata(self.path.with_file_name("last-check"))
            .and_then(|m| m.modified())
            .ok()
            .and_then(|m| m.elapsed().ok())
            .is_none_or(|t| t.as_secs() >= 86400)
    }

    fn check(&mut self, manual: bool) {
        if self.checking {
            return;
        }
        self.checking = true;
        if manual {
            self.message("Checking GitHub for updates…".into());
        }
        let sender = self.sender.clone();
        thread::spawn(move || sender.post(Command::Checked(update::latest(), manual)));
    }

    fn tray_event(&mut self, event: u32) {
        match event {
            WM_LBUTTONDBLCLK => self.command(Command::Toggle),
            windows_sys::Win32::UI::Shell::NIN_BALLOONUSERCLICK => {
                let edit = self.prompt.take();
                self.show(edit);
            }
            WM_RBUTTONUP | WM_CONTEXTMENU if !self.menu_open => {
                self.menu_open = true;
                let last = self.last.as_ref().map(|l| l.0.clone());
                let sender = self.sender.clone();
                let menu = self.tray.menu(&self.settings, self.snooze.is_some());
                // TrackPopupMenu owns a nested message loop. Keep it off the
                // overlay thread so previews, hotkeys and fades still work.
                thread::spawn(move || {
                    let id = menu.show(last.as_deref());
                    sender.post(Command::Menu(id, last));
                });
            }
            _ => {}
        }
    }

    fn selection(&mut self, id: u32, last: Option<String>) {
        match id {
            1 => self.show(None),
            2 => self.command(Command::Toggle),
            3 => self.show(last),
            4 => self.command(Command::Preview(Some(Box::new(self.settings.clone())))),
            5 => self.command(Command::Startup(!shell::startup())),
            6 => self.command(Command::Folder),
            7 => {
                if let Err(e) = Settings::load(&self.path).and_then(|s| self.commit(s)) {
                    self.message(e);
                }
            }
            8 => self.command(Command::Check),
            9 => self.command(Command::Quit),
            30..=95 => {
                let next = Settings {
                    dim_percent: id as i32,
                    ..self.settings.clone()
                };
                if let Err(e) = self.commit(next) {
                    self.message(e);
                }
            }
            115 | 130 | 160 => self.command(Command::Snooze((id - 100) as u64)),
            _ => {}
        }
    }

    fn sample(&mut self) {
        let now = Instant::now();
        if self.snooze.is_some_and(|until| now >= until) {
            self.snooze = None;
        }
        if self
            .preview
            .as_ref()
            .is_some_and(|(until, _)| now >= *until)
        {
            self.preview = None;
        }
        let (icon, status, deadline) = if let Some((until, _)) = &self.preview {
            self.gate = Gate::default();
            (DIM, "Previewing".into(), Some(*until))
        } else if !self.settings.enabled || self.snooze.is_some() {
            self.gate = Gate::default();
            self.proposal = None;
            let label = self.snooze.map_or_else(
                || "Paused".to_owned(),
                |end| {
                    format!(
                        "Paused · {} min",
                        end.duration_since(now).as_secs() / 60 + 1
                    )
                },
            );
            (
                PAUSE,
                label,
                self.snooze
                    .map(|until| until.min(now + Duration::from_secs(30))),
            )
        } else {
            self.detect(now)
        };
        self.tray.status(icon, &status);
        self.status = status;
        #[cfg(feature = "gui")]
        if let Some(panel) = &mut self.panel {
            let changed = {
                let v = &panel.view;
                v.status != self.status
                    || v.preview != self.preview.is_some()
                    || v.snoozed != self.snooze.is_some()
                    || v.last != self.last
            };
            if changed {
                panel.change(|v| {
                    v.status = self.status.clone();
                    v.preview = self.preview.is_some();
                    v.snoozed = self.snooze.is_some();
                    v.last = self.last.clone();
                });
            }
        }
        self.render(now, true);
        unsafe {
            KillTimer(self.host.hwnd, SAMPLE);
            if let Some(t) = deadline {
                SetTimer(
                    self.host.hwnd,
                    SAMPLE,
                    t.saturating_duration_since(Instant::now())
                        .as_millis()
                        .max(10) as u32,
                    None,
                );
            }
        }
    }

    fn detect(&mut self, now: Instant) -> (usize, String, Option<Instant>) {
        let sample = self.detector.sample(
            &self.screens,
            &self.settings,
            #[cfg(feature = "gui")]
            self.panel.as_ref().map(|p| p.pid),
            #[cfg(not(feature = "gui"))]
            None,
        );
        let poll = now + Duration::from_millis(self.settings.poll_interval_ms as u64);
        let mut candidate = None;
        if let Some((focus, coverage)) = sample {
            self.last = Some((focus.name.clone(), coverage));
            #[cfg(feature = "gui")]
            self.suggest(&focus.name, now);
            if self.settings.allows(&focus.name) {
                candidate = Some(focus);
            }
        } else {
            self.proposal = None;
        }
        // One process snapshot for all configured apps, only when it could change
        // an overlay. A normal desktop or a manually paused dimmer does no scans.
        if (candidate.is_some() || self.gate.active.is_some())
            && self.settings.pause_when_auto_pause_apps_running
        {
            if self.scan_after.is_none_or(|t| now >= t) {
                self.recorder = native::running(&self.settings.auto_pause_processes);
                self.scan_after = Some(now + Duration::from_secs(2));
            }
            if let Some(recorder) = &self.recorder {
                self.gate = Gate::default();
                return (PAUSE, format!("Paused · {recorder}"), Some(poll));
            }
        }
        self.gate.update(now, candidate, &self.settings);
        let deadline = Some(
            self.gate
                .deadline(&self.settings)
                .map_or(poll, |d| d.min(poll)),
        );
        if let Some(focus) = &self.gate.active {
            let eligible = (0..self.screens.len())
                .any(|i| engine::target(&self.settings, &self.screens, focus, i, None) > 0);
            let state = if !eligible {
                "No targets"
            } else if self.gate.holding() {
                "Holding"
            } else {
                "Dimming"
            };
            (
                if eligible { DIM } else { WATCH },
                format!("{state} · {}", focus.name),
                deadline,
            )
        } else if self.gate.waiting() {
            (WATCH, "Waiting".into(), deadline)
        } else {
            (WATCH, "Watching".into(), deadline)
        }
    }

    #[cfg(feature = "gui")]
    fn suggest(&mut self, name: &str, now: Instant) {
        let s = &self.settings;
        if !s.show_notifications
            || !s.prompt_for_unknown_apps
            || self.prompted.contains(name)
            || s.app(name).is_some()
            || s.allowlist.iter().chain(&s.blocklist).any(|p| p == name)
        {
            self.proposal = None;
            return;
        }
        if self.proposal.as_ref().is_none_or(|(p, _)| p != name) {
            self.proposal = Some((name.into(), now));
        }
        if self.proposal.as_ref().is_some_and(|(_, t)| {
            now.duration_since(*t) >= Duration::from_millis(s.trigger_delay_ms as u64)
        }) {
            self.prompted.insert(name.into());
            self.prompt = Some(name.into());
            self.tray.notify(&format!(
                "{name} went fullscreen. Click to set an app rule."
            ));
            self.proposal = None;
        }
    }

    fn render(&mut self, now: Instant, update: bool) {
        let preview = Focus {
            name: String::new(),
            display: self.screens.iter().position(|d| d.primary).unwrap_or(0),
        };
        let (s, focus) = if let Some((_, s)) = &self.preview {
            (s.as_ref(), Some(&preview))
        } else {
            (&self.settings, self.gate.active.as_ref())
        };
        let track = self.preview.is_none()
            && focus.is_some()
            && s.reveal_under_cursor
            && self.screens.len() > 1;
        if track != self.tracking {
            self.tracking = track;
            self.timer(POINTER, track, 80);
        }
        if !update && !track {
            return;
        }
        let cursor = if track {
            native::pointer(&self.screens)
        } else {
            None
        };
        let mut failure = None;
        for (i, overlay) in self.overlays.iter_mut().enumerate() {
            let amount = focus.map_or(0, |f| engine::target(s, &self.screens, f, i, cursor));
            if amount != 0 && overlay.is_none() {
                match Overlay::new(self.screens[i].bounds, now) {
                    Ok(o) => *overlay = Some(o),
                    Err(e) => {
                        failure = Some(e);
                        continue;
                    }
                }
            }
            if let Some(o) = overlay {
                let ms = if focus.is_some_and(|f| f.display == i)
                    || self.gate.protected_display() == Some(i)
                {
                    0
                } else {
                    s.fade_duration_ms
                };
                o.set(amount, ms, now);
            }
        }
        self.frame(now);
        if let Some(e) = failure {
            self.message(format!("Couldn’t dim a display. {e}"));
        }
    }

    fn frame(&mut self, now: Instant) {
        let mut running = false;
        for overlay in self.overlays.iter_mut().flatten() {
            running |= overlay.frame(now);
        }
        if running != self.animating {
            self.animating = running;
            self.timer(ANIMATE, running, 16);
        }
    }

    fn timer(&self, id: usize, enabled: bool, ms: u32) {
        unsafe {
            if enabled {
                SetTimer(self.host.hwnd, id, ms, None);
            } else {
                KillTimer(self.host.hwnd, id);
            }
        }
    }
}
