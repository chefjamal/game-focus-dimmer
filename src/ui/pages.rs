use super::*;
use crate::{
    settings::{Action, MonitorRule},
    update,
};
use rfd::FileDialog;

impl Panel {
    pub(super) fn overview(&mut self, ui: &mut Ui) {
        let s = &mut self.draft.settings;
        landscape::stage(ui, &self.texture, &self.screens, s);
        if self.screens.len() < 2 {
            ui.label(sub("Connect a second display to start dimming."));
        }
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.;
            ui.label(title("Dim strength"));
            slider(ui, &mut s.dim_percent, 10..=95, "%");
        });
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.;
            ui.horizontal(|ui| {
                ui.label(title("Detection mode"));
                right(ui, |ui| {
                    if ui
                        .add(Button::new(RichText::new("Edit rules  ›").color(ACCENT)).frame(false))
                        .clicked()
                    {
                        self.page = 2;
                    }
                });
            });
            ui.horizontal(|ui| {
                let width = (ui.available_width() - 10.) / 2.;
                for (id, label, help) in [
                    ("blocklist", "Automatic", "Skip apps on the blocklist"),
                    ("allowlist", "Allowlist", "Only dim for listed apps"),
                ] {
                    let (r, response) = ui.allocate_exact_size(vec2(width, 64.), Sense::click());
                    if response.clicked() {
                        s.mode = id.into();
                    }
                    let active = s.mode == id;
                    let p = ui.painter();
                    p.rect_filled(
                        r,
                        9,
                        if active {
                            TINT
                        } else if response.hovered() {
                            HOVER
                        } else {
                            SIDE
                        },
                    );
                    p.rect_stroke(
                        r,
                        9,
                        Stroke::new(
                            1_f32,
                            if active || response.has_focus() {
                                ACCENT
                            } else {
                                LINE
                            },
                        ),
                        StrokeKind::Inside,
                    );
                    let c = r.left_top() + vec2(20., 21.);
                    p.circle_stroke(
                        c,
                        7.,
                        Stroke::new(1.5_f32, if active { ACCENT } else { MUTED }),
                    );
                    if active {
                        p.circle_filled(c, 3.8, ACCENT);
                    }
                    p.text(
                        c + vec2(16., -1.),
                        Align2::LEFT_CENTER,
                        label,
                        bold_id(16.),
                        if active { ACCENT } else { TEXT },
                    );
                    p.text(
                        c + vec2(16., 22.),
                        Align2::LEFT_CENTER,
                        help,
                        FontId::proportional(14.),
                        MUTED,
                    );
                    response.on_hover_cursor(CursorIcon::PointingHand);
                }
            });
        });
    }

    pub(super) fn displays(&mut self, ui: &mut Ui) {
        let s = &mut self.draft.settings;
        let main = self.screens.iter().find(|d| d.primary).map(|d| d.bounds);
        card(ui, |ui| {
            toggle(
                ui,
                "Follow fullscreen on any display",
                "Keep the active display bright, even when it’s a secondary screen.",
                &mut s.any_display,
            );
            ui.separator();
            toggle(
                ui,
                "Reveal under pointer",
                "Temporarily brighten a dimmed display while the pointer is there.",
                &mut s.reveal_under_cursor,
            );
        });
        for display in &self.screens {
            let device = &display.device;
            let name = format!(
                "Display {}{}",
                display.number(),
                if display.primary { "  ·  Primary" } else { "" }
            );
            let bounds = display.bounds;
            let position = match main {
                Some(p) if bounds.bottom <= p.top => "Above primary",
                Some(p) if bounds.top >= p.bottom => "Below primary",
                Some(p) if bounds.right <= p.left => "Left of primary",
                Some(p) if bounds.left >= p.right => "Right of primary",
                _ => "",
            };
            let dims = format!("{} × {}", bounds.width(), bounds.height());
            card(ui, |ui| {
                if display.primary && !s.any_display {
                    ui.label(title(&name));
                    ui.label(sub(format!("{dims}    ·    Always bright")));
                    return;
                }
                let mut rule = s.display(device).cloned().unwrap_or_else(|| MonitorRule {
                    device_name: device.clone(),
                    enabled: true,
                    dim_percent: None,
                });
                let original = rule.clone();
                toggle(
                    ui,
                    &name,
                    &format!(
                        "{dims}   ·   {}{}",
                        if position.is_empty() {
                            String::new()
                        } else {
                            format!("{position}   ·   ")
                        },
                        "Dim when inactive"
                    ),
                    &mut rule.enabled,
                );
                if rule.enabled {
                    custom_level(ui, &mut rule.dim_percent, s.dim_percent);
                }
                if rule != original {
                    s.monitor_rules
                        .retain(|d| !d.device_name.eq_ignore_ascii_case(device));
                    s.monitor_rules.push(rule);
                }
            });
        }
        if self.screens.len() < 2 {
            ui.label(sub("Connect another display to configure its dim level."));
        }
    }

    pub(super) fn rules(&mut self, ui: &mut Ui) {
        let mut add = None;
        card(ui, |ui| {
            ui.horizontal(|ui| {
                let text = ui.add(
                    TextEdit::singleline(&mut self.new_app)
                        .hint_text("Process name or game.exe")
                        .desired_width(ui.available_width() - 250.)
                        .margin(Margin::symmetric(10, 6)),
                );
                if ui.button("Browse…").clicked()
                    && let Some(path) = FileDialog::new()
                        .add_filter("Windows app", &["exe"])
                        .pick_file()
                {
                    add = Some(path.to_string_lossy().into_owned());
                }
                if ui.add(primary("Add rule")).clicked()
                    || (text.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
                {
                    add = Some(self.new_app.clone());
                }
            });
            if let Some((name, coverage)) = &self.last {
                ui.horizontal_wrapped(|ui| {
                    let allowed = self.draft.finish().allows(name);
                    let action = if allowed { "Will dim" } else { "Excluded" };
                    ui.label(sub(format!(
                        "Last fullscreen   ·   {name}   ·   {coverage}% coverage   ·   {action}"
                    )));
                    if ui.button("Edit rule").clicked() {
                        add = Some(name.clone());
                    }
                });
            }
        });
        if let Some(name) = add {
            self.add_rule(name);
        }
        let s = &mut self.draft.settings;
        let mut remove = None;
        for (i, rule) in s.app_rules.iter_mut().enumerate() {
            ui.push_id(&rule.process_name, |ui| {
                card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            [ui.available_width() - 110., 28.],
                            Label::new(title(&rule.process_name))
                                .truncate()
                                .halign(Align::Min),
                        );
                        right(ui, |ui| {
                            if ui.button("Remove").clicked() {
                                remove = Some(i);
                            }
                        });
                    });
                    ui.horizontal(|ui| {
                        for (action, label) in [
                            (Action::Default, "Use mode"),
                            (Action::AlwaysDim, "Always dim"),
                            (Action::NeverDim, "Never dim"),
                        ] {
                            ui.selectable_value(&mut rule.action, action, label);
                        }
                    });
                    if rule.action != Action::NeverDim {
                        custom_level(ui, &mut rule.dim_percent, s.dim_percent);
                    }
                    let mut notes = rule.notes.clone().unwrap_or_default();
                    if ui
                        .add(
                            TextEdit::singleline(&mut notes)
                                .hint_text("Optional notes")
                                .desired_width(f32::INFINITY)
                                .margin(6),
                        )
                        .changed()
                    {
                        rule.notes = (!notes.is_empty()).then_some(notes);
                    }
                })
            });
        }
        if let Some(i) = remove {
            s.app_rules.remove(i);
        }
        card(ui, |ui| {
            ui.label(title("Detection lists"));
            ui.label(sub(
                "One process per line. Explicit app rules take priority over both lists.",
            ));
            ui.columns(2, |cols| {
                cols[0].label(title("Blocklist"));
                list_box(&mut cols[0], "blocked", &mut self.draft.blocked);
                cols[1].label(title("Allowlist"));
                list_box(&mut cols[1], "allowed", &mut self.draft.allowed);
            });
        });
    }

    pub(super) fn timing(&mut self, ui: &mut Ui) {
        let s = &mut self.draft.settings;
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.;
            for (label, hint, value, max) in [
                (
                    "Trigger delay",
                    "Wait for a stable fullscreen window before dimming.",
                    &mut s.trigger_delay_ms,
                    10000,
                ),
                (
                    "Release delay",
                    "Hold the dim level through brief focus changes.",
                    &mut s.release_delay_ms,
                    10000,
                ),
                (
                    "Fade duration",
                    "Set to zero for instant transitions.",
                    &mut s.fade_duration_ms,
                    3000,
                ),
            ] {
                ui.label(title(label));
                ui.label(sub(hint));
                slider(ui, value, 0..=max, " ms");
            }
        });
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.;
            ui.label(title("Fullscreen coverage"));
            ui.label(sub(
                "Minimum percentage of the display covered by the window.",
            ));
            slider(ui, &mut s.fullscreen_coverage_percent, 85..=100, "%");
            ui.label(title("Recheck interval"));
            ui.label(sub("Check for size changes between foreground events."));
            slider(ui, &mut s.poll_interval_ms, 200..=2000, " ms");
        });
    }

    pub(super) fn preferences(&mut self, ui: &mut Ui) {
        let s = &mut self.draft.settings;
        card(ui, |ui| {
            if toggle(
                ui,
                "Start with Windows",
                "Launch quietly in the notification area.",
                &mut self.startup,
            ) {
                self.session.post(Command::Startup(self.startup));
            }
            ui.separator();
            toggle(
                ui,
                "Global shortcut",
                "Pause or resume from any app.",
                &mut s.hotkey_enabled,
            );
            if s.hotkey_enabled {
                ui.horizontal(|ui| {
                    ui.add(
                        TextEdit::singleline(&mut s.hotkey)
                            .desired_width(165.)
                            .margin(6),
                    );
                    ui.label(sub("Example   Ctrl+Shift+F8"));
                });
            }
        });
        card(ui, |ui| {
            toggle(
                ui,
                "Pause for recording apps",
                "Suspend dimming while any of these processes are running.",
                &mut s.pause_when_auto_pause_apps_running,
            );
            if s.pause_when_auto_pause_apps_running {
                ui.add(
                    TextEdit::singleline(&mut self.draft.pause)
                        .desired_width(f32::INFINITY)
                        .margin(7)
                        .hint_text("obs64, obs32, obs"),
                );
            }
            ui.separator();
            toggle(
                ui,
                "Show notifications",
                "Use Windows notifications for status changes.",
                &mut s.show_notifications,
            );
            if s.show_notifications {
                toggle(
                    ui,
                    "Suggest new rules",
                    "Notify once per new fullscreen app each session.",
                    &mut s.prompt_for_unknown_apps,
                );
            }
        });
        card(ui, |ui| {
            ui.label(title("Settings file"));
            ui.label(sub(
                "Import to review before saving. Export includes unsaved changes.",
            ));
            ui.horizontal_wrapped(|ui| {
                if ui.button("Import…").clicked()
                    && let Some(file) = FileDialog::new()
                        .add_filter("Settings", &["json"])
                        .pick_file()
                {
                    match Settings::load(&file) {
                        Ok(s) => {
                            self.draft = Draft::new(s);
                            self.toast("Imported for review. Save changes to apply.");
                        }
                        Err(e) => self.toast(format!("Import failed. {e}")),
                    }
                }
                if ui.button("Export…").clicked()
                    && let Some(file) = FileDialog::new()
                        .add_filter("Settings", &["json"])
                        .set_file_name("game-focus-dimmer.json")
                        .save_file()
                {
                    match self.draft.finish().save(&file) {
                        Ok(()) => self.toast("Settings exported"),
                        Err(e) => self.toast(format!("Export failed. {e}")),
                    }
                }
                if ui.button("Open folder").clicked() {
                    self.session.post(Command::Folder);
                }
            });
        });
        card(ui, |ui| {
            toggle(
                ui,
                "Automatic update checks",
                "Check GitHub at launch, at most once a day.",
                &mut self.draft.settings.check_for_updates,
            );
            ui.horizontal(|ui| {
                if ui.button("Check for updates").clicked() {
                    self.session.post(Command::Check);
                }
                ui.hyperlink_to("View releases", update::RELEASES);
            });
        });
    }
}

fn custom_level(ui: &mut Ui, level: &mut Option<i32>, default: i32) {
    let mut custom = level.is_some();
    if ui.checkbox(&mut custom, "Custom dim strength").changed() {
        *level = custom.then_some(default);
    }
    if let Some(value) = level {
        slider(ui, value, 10..=95, "%");
    }
}

fn list_box(ui: &mut Ui, id: &str, list: &mut String) {
    ScrollArea::vertical()
        .id_salt(id)
        .max_height(155.)
        .show(ui, |ui| {
            ui.add(
                TextEdit::multiline(list)
                    .desired_width(f32::INFINITY)
                    .desired_rows(6)
                    .margin(8),
            );
        });
}
