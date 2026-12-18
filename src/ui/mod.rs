mod landscape;
mod pages;
mod style;

use crate::{
    app::Command,
    engine::Display,
    panel::Session,
    settings::{AppRule, Settings, names, process_name},
};
use eframe::egui::*;
use std::time::{Duration, Instant};
use style::*;

const PAGES: [(&str, &str); 5] = [
    (
        "Overview",
        "Dim your other displays when an app goes fullscreen.",
    ),
    (
        "Displays",
        "Choose which displays dim and how much light to keep.",
    ),
    (
        "App rules",
        "Override automatic detection for individual apps.",
    ),
    ("Timing", "Fine-tune fullscreen detection and transitions."),
    (
        "Preferences",
        "Manage shortcuts, notifications, and settings files.",
    ),
];

pub fn run(session: &Session) -> eframe::Result<()> {
    let mut viewport = ViewportBuilder::default()
        .with_inner_size([900., 650.])
        .with_min_inner_size([770., 510.]);
    // The highest-resolution frame of the original multi-size icon is a PNG.
    let ico = include_bytes!("../../app.ico");
    if let Some(start) = ico.windows(8).rposition(|b| b == b"\x89PNG\r\n\x1a\n")
        && let Ok(icon) = eframe::icon_data::from_png_bytes(&ico[start..])
    {
        viewport = viewport.with_icon(icon);
    }
    let opts = eframe::NativeOptions {
        viewport,
        centered: true,
        ..Default::default()
    };
    let session = session.clone();
    eframe::run_native(
        "Game Focus Dimmer",
        opts,
        Box::new(move |cc| {
            setup(&cc.egui_ctx);
            Ok(Box::new(Panel::new(session, &cc.egui_ctx)))
        }),
    )
}

struct Draft {
    settings: Settings,
    blocked: String,
    allowed: String,
    pause: String,
}

impl Draft {
    fn new(s: Settings) -> Self {
        Self {
            blocked: s.blocklist.join("\n"),
            allowed: s.allowlist.join("\n"),
            pause: s.auto_pause_processes.join(", "),
            settings: s,
        }
    }
    fn finish(&self) -> Settings {
        let mut s = self.settings.clone();
        s.blocklist = names(&self.blocked);
        s.allowlist = names(&self.allowed);
        s.auto_pause_processes = names(&self.pause);
        s.normalize();
        s
    }
}

struct Panel {
    session: Session,
    page: usize,
    texture: TextureHandle,
    saved: Settings,
    draft: Draft,
    screens: Vec<Display>,
    preview: bool,
    snoozed: bool,
    startup: bool,
    status: String,
    last: Option<(String, i32)>,
    revision: u64,
    saving: bool,
    message: Option<(Instant, String)>,
    new_app: String,
    close_dialog: bool,
    quit_after_discard: bool,
    close: bool,
}

impl Panel {
    fn new(session: Session, ctx: &Context) -> Self {
        let saved = {
            let mut view = session.view.lock().unwrap();
            view.ctx = Some(ctx.clone());
            view.settings.clone()
        };
        Self {
            session,
            page: 0,
            texture: landscape::wallpaper(ctx),
            draft: Draft::new(saved.clone()),
            saved,
            screens: Vec::new(),
            preview: false,
            snoozed: false,
            startup: false,
            status: String::new(),
            last: None,
            revision: 0,
            saving: false,
            message: None,
            new_app: String::new(),
            close_dialog: false,
            quit_after_discard: false,
            close: false,
        }
    }

    fn toast(&mut self, text: impl Into<String>) {
        self.message = Some((Instant::now(), text.into()));
    }

    fn sync(&mut self) {
        let session = self.session.clone();
        let mut view = session.view.lock().unwrap();
        self.preview = view.preview;
        self.snoozed = view.snoozed;
        self.startup = view.startup;
        self.screens.clone_from(&view.screens);
        self.status.clone_from(&view.status);
        self.last.clone_from(&view.last);
        if view.revision != self.revision {
            if self.saving || self.draft.finish() == self.saved {
                self.draft = Draft::new(view.settings.clone());
            } else {
                if self.draft.settings.dim_percent == self.saved.dim_percent {
                    self.draft.settings.dim_percent = view.settings.dim_percent;
                }
                self.draft.settings.enabled = view.settings.enabled;
                if self.saved.mode != view.settings.mode
                    || self.saved.app_rules != view.settings.app_rules
                {
                    self.toast(
                        "Settings changed in the tray. Revert to load them or save your edits.",
                    );
                }
            }
            self.revision = view.revision;
            self.saved = view.settings.clone();
            self.saving = false;
        }
        if let Some(message) = view.message.take() {
            self.saving = false;
            self.toast(message);
        }
        if let Some(name) = view.edit.take() {
            self.add_rule(name);
        }
    }

    fn add_rule(&mut self, name: String) {
        let name = process_name(&name);
        if name.is_empty() {
            self.toast("Enter an app name or select an executable.");
            return;
        }
        self.page = 2;
        let rules = &mut self.draft.settings.app_rules;
        let rule = if let Some(index) = rules.iter().position(|r| r.process_name == name) {
            rules.remove(index)
        } else {
            AppRule {
                process_name: name,
                ..Default::default()
            }
        };
        rules.insert(0, rule);
        self.new_app.clear();
    }

    fn sidebar(&mut self, ctx: &Context) {
        SidePanel::left("sidebar")
            .resizable(false)
            .exact_width(199.)
            .frame(
                Frame::new()
                    .fill(SIDE)
                    .inner_margin(Margin::symmetric(14, 22)),
            )
            .show(ctx, |ui| {
                brand(ui);
                ui.add_space(22.);
                ui.spacing_mut().item_spacing.y = 5.;
                for (i, (name, _)) in PAGES.iter().enumerate() {
                    let (r, response) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 43.), Sense::click());
                    if response.clicked() {
                        self.page = i;
                    }
                    let active = self.page == i;
                    if active || response.hovered() || response.has_focus() {
                        ui.painter()
                            .rect_filled(r, 9, if active { TINT } else { HOVER });
                    }
                    let color = if active {
                        ACCENT
                    } else if response.hovered() {
                        TEXT
                    } else {
                        MUTED
                    };
                    icon(ui.painter(), r.left_center() + vec2(23., 0.), i, color);
                    ui.painter().text(
                        r.left_center() + vec2(45., 0.),
                        Align2::LEFT_CENTER,
                        *name,
                        bold_id(16.),
                        color,
                    );
                    response.on_hover_cursor(CursorIcon::PointingHand);
                }
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    ui.horizontal(|ui| {
                        ui.add_space(5.);
                        if ui.add(Button::new(sub("Quit app")).frame(false)).clicked() {
                            if self.draft.finish() != self.saved {
                                self.close_dialog = true;
                                self.quit_after_discard = true;
                            } else {
                                self.session.post(Command::Quit);
                            }
                        }
                        right(ui, |ui| {
                            ui.label(sub(format!("v{}", env!("CARGO_PKG_VERSION"))));
                        });
                    });
                    ui.add_space(6.);
                    ui.separator();
                    ui.add_space(9.);
                    if self.saved.hotkey_enabled {
                        ui.horizontal_wrapped(|ui| {
                            ui.add_space(7.);
                            ui.spacing_mut().item_spacing.x = 4.;
                            for key in self.saved.hotkey.split('+') {
                                Frame::new()
                                    .corner_radius(5)
                                    .fill(CARD)
                                    .stroke(Stroke::new(1_f32, LINE))
                                    .inner_margin(Margin::symmetric(7, 3))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(key.trim())
                                                .font(bold_id(13.))
                                                .color(TEXT),
                                        );
                                    });
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.add_space(7.);
                            ui.label(sub("Toggle dimming"));
                        });
                    }
                });
            });
    }

    fn header(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 3.;
        ui.horizontal(|ui| {
            ui.heading(PAGES[self.page].0);
            right(ui, |ui| {
                let mut enabled = self.saved.enabled && !self.snoozed;
                if switch(ui, &mut enabled)
                    .on_hover_text("Pause or resume dimming")
                    .clicked()
                {
                    self.session.post(Command::Toggle);
                }
                let color = if self.status.starts_with("Paused") {
                    WARN
                } else if self.preview {
                    ACCENT
                } else {
                    MINT
                };
                ui.add(
                    Label::new(RichText::new(&self.status).color(color).font(bold_id(15.)))
                        .truncate(),
                );
                let (dot, _) = ui.allocate_exact_size(vec2(8., 8.), Sense::hover());
                ui.painter().circle_filled(dot.center(), 4., color);
            });
        });
        ui.label(sub(PAGES[self.page].1));
    }

    fn preview_button(&mut self, ui: &mut Ui) {
        let available = self
            .screens
            .iter()
            .any(|d| !d.primary && self.draft.settings.level(&d.device, "") > 0);
        let label = if self.preview {
            "Stop preview"
        } else {
            "Preview for 5s"
        };
        let button = Button::new(RichText::new(label).color(ACCENT).font(bold_id(15.)))
            .fill(TINT)
            .stroke(Stroke::new(1_f32, rgb(79, 70, 119)))
            .min_size(vec2(133., 36.));
        if ui
            .add_enabled(available || self.preview, button)
            .on_disabled_hover_text("Connect and enable a secondary display to preview.")
            .on_hover_text(
                "Try the current dim levels on your secondary displays. Esc stops the preview.",
            )
            .clicked()
        {
            self.session.post(Command::Preview(
                (!self.preview).then(|| Box::new(self.draft.finish())),
            ));
        }
    }

    fn footer(&mut self, ctx: &Context) {
        let changed = self.draft.finish() != self.saved;
        TopBottomPanel::bottom("actions")
            .frame(
                Frame::new()
                    .fill(BG)
                    .inner_margin(Margin::symmetric(30, 17)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if self.page < 2 {
                        self.preview_button(ui);
                    } else if self.saved.enabled
                        && !self.snoozed
                        && ui.button("Pause for 15 min").clicked()
                    {
                        self.session.post(Command::Snooze(15));
                    }
                    right(ui, |ui| {
                        if ui
                            .add_enabled(changed && !self.saving, primary("Save changes"))
                            .clicked()
                        {
                            self.save();
                        }
                        if ui
                            .add_enabled(changed, Button::new("Revert").frame(false))
                            .clicked()
                        {
                            self.draft = Draft::new(self.saved.clone());
                            if self.preview {
                                self.session.post(Command::Preview(None));
                            }
                        }
                    });
                });
            });
    }

    fn save(&mut self) {
        self.saving = true;
        self.session
            .post(Command::Apply(Box::new(self.draft.finish())));
    }

    fn dialogs(&mut self, ctx: &Context) {
        if self.close_dialog {
            Modal::new(Id::new("discard")).show(ctx, |ui| {
                ui.set_width(325.);
                ui.label(title("Discard unsaved changes?"));
                ui.horizontal(|ui| {
                    if ui.button("Keep editing").clicked() {
                        self.close_dialog = false;
                    }
                    if ui
                        .button(if self.quit_after_discard {
                            "Discard and quit"
                        } else {
                            "Discard and close"
                        })
                        .clicked()
                    {
                        if self.quit_after_discard {
                            self.session.post(Command::Quit);
                        }
                        self.close = true;
                    }
                });
            });
        }
        if let Some((at, message)) = &self.message {
            let duration = Duration::from_secs(if message == "Changes saved" { 2 } else { 7 });
            if at.elapsed() >= duration {
                self.message = None;
                return;
            }
            ctx.request_repaint_after(duration.saturating_sub(at.elapsed()));
            let mut dismiss = false;
            Area::new(Id::new("message"))
                .order(Order::Foreground)
                .anchor(Align2::CENTER_BOTTOM, vec2(95., -78.))
                .show(ctx, |ui| {
                    Frame::new()
                        .fill(HOVER)
                        .corner_radius(10)
                        .stroke(Stroke::new(1_f32, ACCENT))
                        .inner_margin(12)
                        .show(ui, |ui| {
                            ui.set_max_width(475.);
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(message).size(15.));
                                if ui.small_button("×").clicked() {
                                    dismiss = true;
                                }
                            });
                        });
                });
            if dismiss {
                self.message = None;
            }
        }
    }
}

impl eframe::App for Panel {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.sync();
        if self.close {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        if ctx.input(|i| i.viewport().close_requested()) && self.draft.finish() != self.saved {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.close_dialog = true;
            self.quit_after_discard = false;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.preview {
                self.session.post(Command::Preview(None));
            }
            self.close_dialog = false;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::S)) && !self.close_dialog {
            self.save();
        }
        self.sidebar(ctx);
        self.footer(ctx);
        CentralPanel::default()
            .frame(Frame::new().fill(BG).inner_margin(Margin {
                left: 30,
                right: 30,
                top: 22,
                bottom: 0,
            }))
            .show(ctx, |ui| {
                ui.scope(|ui| self.header(ui));
                ui.add_space(10.);
                ScrollArea::vertical()
                    .id_salt(self.page)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 14.;
                        match self.page {
                            0 => self.overview(ui),
                            1 => self.displays(ui),
                            2 => self.rules(ui),
                            3 => self.timing(ui),
                            _ => self.preferences(ui),
                        }
                        ui.add_space(4.);
                    });
            });
        self.dialogs(ctx);
    }
}
