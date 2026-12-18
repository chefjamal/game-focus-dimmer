//! A small procedural desktop wallpaper for comparing the proposed dim levels.
use super::style::*;
use crate::{engine::Display, settings::Settings};
use eframe::egui::*;

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let k = t.clamp(0., 1.);
    let blend = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * k).round() as u8;
    rgb(
        blend(a.r(), b.r()),
        blend(a.g(), b.g()),
        blend(a.b(), b.b()),
    )
}

fn noise(seed: usize) -> f32 {
    let mut x = (seed as u32).wrapping_mul(0x9e3779b9);
    x = (x ^ (x >> 16)).wrapping_mul(0x85ebca6b);
    (x ^ (x >> 13)) as f32 / u32::MAX as f32
}

fn ridge(x: f32, seed: usize) -> f32 {
    let mut h = 0.;
    for i in 0..7 {
        let v = x * (5 << i) as f32;
        let n = seed * 117 + i * 43 + v.floor() as usize;
        h += (noise(n) + (noise(n + 1) - noise(n)) * v.fract() - 0.5) * 0.32 / (1 << i) as f32;
    }
    h
}

pub fn wallpaper(ctx: &Context) -> TextureHandle {
    let (w, h) = (640, 360);
    let mut pixels = vec![BG; w * h];
    for x in 0..w {
        let u = x as f32 / w as f32;
        let mountains = [
            (0.57 + ridge(u, 6), rgb(141, 100, 196)),
            (0.64 + ridge(u, 16), rgb(98, 72, 178)),
            (0.69 + ridge(u, 11), rgb(66, 51, 140)),
            (0.79 + ridge(u, 5), rgb(38, 35, 102)),
            (
                0.98 - 0.42 * (u - 0.54).abs() + ridge(u, 20) * 0.48 - noise(x) * 0.027,
                rgb(20, 21, 65),
            ),
        ];
        for y in 0..h {
            let v = y as f32 / h as f32;
            let d = ((u - 0.65).powi(2) * 3.16 + (v - 0.42).powi(2)).sqrt();
            let mut color = mix(rgb(32, 32, 104), rgb(128, 91, 224), v * 2.7);
            color = mix(color, rgb(253, 139, 170), (v - 0.26) * 3.);
            color = mix(color, rgb(255, 194, 139), 0.97 - 2.95 * d);
            if noise(x + y * w) > 0.9988 && v < 0.37 {
                color = mix(color, Color32::WHITE, 0.68 - v);
            }
            if d < 0.105 {
                color = mix(rgb(255, 251, 214), rgb(255, 191, 137), (v - 0.32) * 5.);
            }
            for (height, base) in mountains {
                if v >= height {
                    color = mix(base, rgb(240, 140, 196), (v - height) * 0.95);
                }
            }
            pixels[y * w + x] = color;
        }
    }
    // Conifer silhouettes frame both edges.
    for i in 0..115 {
        let x = (noise(i + 9) * w as f32) as i32;
        let u = x as f32 / w as f32;
        let scale = (u - 0.54).abs().powf(1.7);
        let top = (h as f32 * (0.99 - scale * (0.49 + noise(i + 400) * 1.12))) as usize;
        for y in top..h {
            let dy = (y - top) as f32;
            let radius = (dy * 0.135 * (0.55 + 0.45 * noise(y / 3 + i * 53))) as i32;
            for k in (x - radius).max(0)..=(x + radius).min(w as i32 - 1) {
                pixels[y * w + k as usize] = rgb(13, 15, 48);
            }
        }
    }
    ctx.load_texture(
        "dusk",
        ColorImage {
            size: [w, h],
            pixels,
        },
        TextureOptions::LINEAR,
    )
}

pub fn stage(ui: &mut Ui, tex: &TextureHandle, displays: &[Display], s: &Settings) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 209.), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 14, rgb(27, 28, 42));
    let bg = p.with_clip_rect(p.clip_rect().intersect(r.shrink(1.)));
    for i in (0..46).rev() {
        let width = (0.28 + i as f32 / 66.) * r.width();
        let k = 1. - i as f32 / 46.;
        bg.add(Shape::ellipse_filled(
            r.center() - vec2(0., 20.),
            vec2(width * 0.51, 118. - 70. * k),
            mix(rgb(27, 28, 42), rgb(56, 48, 90), k),
        ));
    }
    p.rect_stroke(r, 14, Stroke::new(1_f32, LINE), StrokeKind::Inside);
    let count = displays.len();
    if count == 0 {
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            "Waiting for a display…",
            bold_id(16.),
            MUTED,
        );
        return;
    }
    let slot = ((r.width() - 24.) / count as f32).min(255.);
    for (i, d) in displays.iter().enumerate() {
        let x = r.center().x + (i as f32 - (count as f32 - 1.) * 0.5) * slot;
        let dim = if d.primary { 0 } else { s.level(&d.device, "") };
        let aspect = (d.bounds.width() as f32 / d.bounds.height().max(1) as f32).clamp(0.55, 2.4);
        let width = (slot - 13.).min(aspect * 124.).max(10.);
        let height = width / aspect;
        let center = pos2(x, r.top() + 85.);
        let shell = Rect::from_center_size(center, vec2(width, height));
        let base = shell.bottom() + 13.;
        p.add(Shape::ellipse_filled(
            pos2(x, base + 2.),
            vec2(width * 0.42, 4.),
            Color32::from_black_alpha(52),
        ));
        p.rect_filled(
            Rect::from_center_size(pos2(x, base - 7.), vec2(width * 0.10, 15.)),
            1,
            rgb(80, 81, 104),
        );
        p.rect_filled(
            Rect::from_center_size(pos2(x, base), vec2(width * 0.32, 3.)),
            2,
            rgb(130, 131, 152),
        );
        p.rect_filled(shell, 6, rgb(12, 13, 22));
        p.rect_stroke(
            shell,
            6,
            Stroke::new(
                1.2_f32,
                if d.primary {
                    ACCENT
                } else {
                    rgb(100, 103, 127)
                },
            ),
            StrokeKind::Inside,
        );
        let glass = shell.shrink(5.);
        let extent = (aspect / (16. / 9.)).min(1.) * 0.5;
        let uv = Rect::from_min_max(pos2(0.5 - extent, 0.), pos2(0.5 + extent, 1.));
        p.image(tex.id(), glass, uv, Color32::WHITE);
        p.rect_filled(glass, 1, Color32::from_black_alpha((dim * 255 / 100) as u8));
        let role = if d.primary {
            "Primary".to_owned()
        } else if dim == 0 {
            "Keep bright".to_owned()
        } else {
            format!("{dim}% dim")
        };
        let name = if slot > 179. {
            format!("Display {}   ·   {role}", d.number())
        } else if slot > 112. {
            format!("{} · {role}", d.number())
        } else {
            d.number().to_owned()
        };
        p.text(
            pos2(x, r.bottom() - 24.),
            Align2::CENTER_CENTER,
            name,
            bold_id(14.),
            if d.primary { ACCENT } else { MUTED },
        );
    }
}
