use eframe::egui::*;

pub const BG: Color32 = rgb(18, 19, 26);
pub const SIDE: Color32 = rgb(23, 24, 33);
pub const CARD: Color32 = rgb(29, 31, 42);
pub const LINE: Color32 = rgb(50, 53, 70);
pub const HOVER: Color32 = rgb(44, 46, 61);
pub const TEXT: Color32 = rgb(242, 243, 250);
pub const MUTED: Color32 = rgb(166, 170, 192);
pub const ACCENT: Color32 = rgb(179, 163, 255);
pub const TINT: Color32 = rgb(50, 45, 79);
pub const MINT: Color32 = rgb(96, 224, 182);
pub const WARN: Color32 = rgb(255, 172, 137);
pub const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub fn setup(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let dir = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or("C:\\Windows".into()))
        .join("Fonts");
    let mut regular = fonts.families[&FontFamily::Proportional].clone();
    let mut bold = regular.clone();
    for (name, file, family) in [
        ("ui", "segoeui.ttf", &mut regular),
        ("semibold", "seguisb.ttf", &mut bold),
    ] {
        if let Ok(bytes) = std::fs::read(dir.join(file)) {
            fonts
                .font_data
                .insert(name.into(), FontData::from_owned(bytes).into());
            family.insert(0, name.into());
        }
    }
    fonts.families.insert(FontFamily::Proportional, regular);
    fonts.families.insert(FontFamily::Name("bold".into()), bold);
    ctx.set_fonts(fonts);
    ctx.set_theme(Theme::Dark);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(10., 10.);
        s.spacing.button_padding = vec2(13., 6.);
        s.spacing.interact_size.y = 30.;
        s.spacing.slider_width = 220.;
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(15.));
        s.text_styles.insert(TextStyle::Button, bold_id(15.));
        s.text_styles.insert(TextStyle::Heading, bold_id(28.));
        s.text_styles
            .insert(TextStyle::Small, FontId::proportional(13.));
        let v = &mut s.visuals;
        v.override_text_color = Some(TEXT);
        v.panel_fill = BG;
        v.window_fill = CARD;
        v.faint_bg_color = SIDE;
        v.extreme_bg_color = BG;
        v.selection.bg_fill = TINT;
        v.selection.stroke = Stroke::new(1.5_f32, ACCENT);
        v.hyperlink_color = ACCENT;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1_f32, LINE);
        for (w, fill, edge) in [
            (&mut v.widgets.inactive, rgb(39, 41, 55), rgb(60, 63, 82)),
            (&mut v.widgets.hovered, rgb(55, 56, 76), rgb(111, 104, 155)),
            (&mut v.widgets.active, TINT, ACCENT),
            (&mut v.widgets.open, TINT, ACCENT),
        ] {
            w.weak_bg_fill = fill;
            w.bg_fill = fill;
            w.bg_stroke = Stroke::new(1_f32, edge);
            w.fg_stroke = Stroke::new(1.5_f32, TEXT);
            w.corner_radius = CornerRadius::same(7);
            w.expansion = 0.;
        }
    });
}

pub fn bold_id(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}
pub fn title(s: impl Into<String>) -> RichText {
    RichText::new(s).font(bold_id(17.)).color(TEXT)
}
pub fn sub(s: impl Into<String>) -> RichText {
    RichText::new(s).size(14.).color(MUTED)
}
pub fn primary(text: &str) -> Button<'_> {
    Button::new(
        RichText::new(text)
            .font(bold_id(15.))
            .color(rgb(25, 21, 46)),
    )
    .fill(ACCENT)
    .stroke(Stroke::NONE)
    .min_size(vec2(118., 36.))
}
pub fn card(ui: &mut Ui, content: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1_f32, LINE))
        .corner_radius(13)
        .inner_margin(Margin::symmetric(19, 16))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            content(ui);
        });
}
pub fn right(ui: &mut Ui, content: impl FnOnce(&mut Ui)) {
    ui.with_layout(Layout::right_to_left(Align::Center), content);
}
pub fn switch(ui: &mut Ui, value: &mut bool) -> Response {
    let (r, mut response) = ui.allocate_exact_size(vec2(44., 24.), Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    let t = ui.ctx().animate_bool_with_time(response.id, *value, 0.12);
    let fill = if *value { ACCENT } else { rgb(72, 75, 94) };
    let p = ui.painter();
    p.rect_filled(r, 13, fill);
    if response.hovered() || response.has_focus() {
        p.rect_stroke(
            r.expand(2.),
            14,
            Stroke::new(1_f32, ACCENT),
            StrokeKind::Outside,
        );
    }
    p.circle_filled(
        pos2(r.left() + 12. + 20. * t, r.center().y),
        8.5,
        if *value { TINT } else { TEXT },
    );
    response.on_hover_cursor(CursorIcon::PointingHand)
}
pub fn toggle(ui: &mut Ui, label: &str, hint: &str, value: &mut bool) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            vec2(ui.available_width() - 62., 0.),
            Layout::top_down(Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.y = 2.;
                ui.label(title(label));
                if !hint.is_empty() {
                    ui.label(sub(hint));
                }
            },
        );
        right(ui, |ui| changed = switch(ui, value).changed());
    });
    changed
}
pub fn slider(ui: &mut Ui, value: &mut i32, range: std::ops::RangeInclusive<i32>, unit: &str) {
    ui.horizontal(|ui| {
        let width = (ui.available_width() - 108.).max(60.);
        ui.spacing_mut().slider_width = width;
        ui.spacing_mut().slider_rail_height = 6.;
        ui.visuals_mut().slider_trailing_fill = true;
        ui.visuals_mut().selection.bg_fill = ACCENT;
        ui.add(
            Slider::new(value, range.clone())
                .show_value(false)
                .trailing_fill(true),
        );
        right(ui, |ui| {
            ui.add_sized(
                [88., 32.],
                DragValue::new(value).speed(1).range(range).suffix(unit),
            )
            .on_hover_text("Click to type an exact value, or drag to adjust.");
        });
    });
}

pub fn icon(p: &Painter, c: Pos2, id: usize, color: Color32) {
    let st = Stroke::new(1.65_f32, color);
    let rect = |x, y, w, h| {
        p.rect_stroke(
            Rect::from_center_size(c + vec2(x, y), vec2(w, h)),
            2,
            st,
            StrokeKind::Middle,
        );
    };
    let line = |x, y, a, b| {
        p.line_segment([c + vec2(x, y), c + vec2(a, b)], st);
    };
    match id {
        0 => {
            for x in [-5., 5.] {
                for y in [-5., 5.] {
                    rect(x, y, 6.6, 6.6);
                }
            }
        }
        1 => {
            rect(0., -2., 19., 13.);
            line(0., 5., 0., 8.);
            line(-5., 8., 5., 8.);
        }
        2 => {
            for y in [-6., 0., 6.] {
                line(-3., y, 9., y);
                p.circle_filled(c + vec2(-8., y), 1.55, color);
            }
        }
        3 => {
            p.circle_stroke(c, 9., st);
            line(0., -5., 0., 0.);
            line(0., 0., 4., 2.5);
        }
        4 => {
            for (x, y) in [(-3., -6.), (4., 0.), (-2., 6.)] {
                line(-9., y, x - 2., y);
                line(x + 2., y, 9., y);
                p.circle_stroke(c + vec2(x, y), 2., st);
            }
        }
        5 => {
            line(-9., 0., 7., 0.);
            line(3., -4., 7., 0.);
            line(3., 4., 7., 0.);
            line(-1., -8., -8., -8.);
            line(-8., -8., -8., 8.);
            line(-8., 8., -1., 8.);
        }
        _ => {}
    }
}

pub fn brand(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.), Sense::hover());
    let p = ui.painter();
    let origin = r.left_center() + vec2(25., 0.);
    p.rect_filled(Rect::from_center_size(origin, vec2(40., 40.)), 12, ACCENT);
    p.circle_filled(origin + vec2(-1., 0.), 12.5, TINT);
    p.circle_filled(origin + vec2(4., -4.), 10.8, ACCENT);
    let star = origin + vec2(7., -6.);
    p.add(Shape::convex_polygon(
        vec![
            star + vec2(0., -5.),
            star + vec2(3.5, 0.),
            star + vec2(0., 5.),
            star + vec2(-3.5, 0.),
        ],
        TINT,
        Stroke::NONE,
    ));
    p.text(
        origin + vec2(31., -10.),
        Align2::LEFT_CENTER,
        "Game Focus",
        bold_id(18.),
        TEXT,
    );
    p.text(
        origin + vec2(31., 11.),
        Align2::LEFT_CENTER,
        "Dimmer",
        bold_id(18.),
        ACCENT,
    );
}
