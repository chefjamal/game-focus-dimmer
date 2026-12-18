use crate::settings::Settings;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Bounds {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Bounds {
    pub fn width(self) -> i32 {
        self.right - self.left
    }
    pub fn height(self) -> i32 {
        self.bottom - self.top
    }

    pub fn coverage(self, window: Self) -> i32 {
        let w = self
            .right
            .min(window.right)
            .saturating_sub(self.left.max(window.left))
            .max(0);
        let h = self
            .bottom
            .min(window.bottom)
            .saturating_sub(self.top.max(window.top))
            .max(0);
        let area = i64::from(self.width()) * i64::from(self.height());
        if area <= 0 {
            return 0;
        }
        ((i64::from(w) * i64::from(h) * 100) / area) as i32
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Display {
    pub device: String,
    pub bounds: Bounds,
    pub primary: bool,
}

#[cfg(feature = "gui")]
impl Display {
    pub fn number(&self) -> &str {
        self.device
            .strip_prefix(r"\\.\DISPLAY")
            .unwrap_or(&self.device)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Focus {
    pub name: String,
    pub display: usize,
}

#[derive(Default)]
pub struct Gate {
    pub active: Option<Focus>,
    entering: Option<(Focus, Instant)>,
    leaving: Option<Instant>,
}

impl Gate {
    pub fn waiting(&self) -> bool {
        self.entering.is_some()
    }
    pub fn holding(&self) -> bool {
        self.leaving.is_some()
    }

    // Only the foreground app on its original display may reuse a running session.
    pub fn update(&mut self, now: Instant, next: Option<Focus>, s: &Settings) {
        if let Some(next) = next {
            self.leaving = None;
            if self.active.as_ref() == Some(&next) {
                self.entering = None;
                return;
            }
            if self
                .entering
                .as_ref()
                .is_none_or(|(target, _)| target != &next)
            {
                self.entering = Some((next, now));
            }
            let (_, start) = self.entering.as_ref().unwrap();
            if now.duration_since(*start) >= Duration::from_millis(s.trigger_delay_ms as u64) {
                self.active = self.entering.take().map(|(focus, _)| focus);
            } else {
                self.active = None;
            }
        } else {
            self.entering = None;
            if self.active.is_some() {
                let lost = *self.leaving.get_or_insert(now);
                if now.duration_since(lost) >= Duration::from_millis(s.release_delay_ms as u64) {
                    *self = Self::default();
                }
            }
        }
    }

    pub fn protected_display(&self) -> Option<usize> {
        self.active
            .as_ref()
            .map(|f| f.display)
            .or_else(|| self.entering.as_ref().map(|(f, _)| f.display))
    }

    pub fn deadline(&self, s: &Settings) -> Option<Instant> {
        self.entering
            .as_ref()
            .map(|(_, start)| *start + Duration::from_millis(s.trigger_delay_ms as u64))
            .or_else(|| {
                self.leaving
                    .map(|lost| lost + Duration::from_millis(s.release_delay_ms as u64))
            })
    }
}

pub fn target(
    s: &Settings,
    displays: &[Display],
    focus: &Focus,
    index: usize,
    pointer: Option<usize>,
) -> i32 {
    let d = &displays[index];
    if index == focus.display
        || (!s.any_display && d.primary)
        || (s.reveal_under_cursor && pointer == Some(index))
    {
        return 0;
    }
    s.level(&d.device, &focus.name)
}

pub struct Fade {
    from: u8,
    to: u8,
    start: Instant,
    duration: Duration,
}

impl Fade {
    pub fn clear(now: Instant) -> Self {
        Self {
            from: 0,
            to: 0,
            start: now,
            duration: Duration::ZERO,
        }
    }
    pub fn running(&self, now: Instant) -> bool {
        self.from != self.to && now.duration_since(self.start) < self.duration
    }
    pub fn value(&self, now: Instant) -> u8 {
        if !self.running(now) {
            return self.to;
        }
        let t = now.duration_since(self.start).as_secs_f32() / self.duration.as_secs_f32();
        let k = t * t * (3.0 - 2.0 * t);
        (self.from as f32 + (self.to as f32 - self.from as f32) * k).round() as u8
    }
    pub fn set(&mut self, percent: i32, ms: i32, now: Instant) {
        let to = ((percent.clamp(0, 95) * 255 + 50) / 100) as u8;
        if to == self.to && ms > 0 {
            return;
        }
        self.from = self.value(now);
        self.to = to;
        self.start = now;
        self.duration = Duration::from_millis(ms as u64);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn focus(display: usize) -> Focus {
        Focus {
            name: "game".into(),
            display,
        }
    }

    #[test]
    fn intersection_is_relative_to_monitor_not_window() {
        let d = Bounds {
            left: -1920,
            top: -80,
            right: 0,
            bottom: 1000,
        };
        assert_eq!(d.coverage(d), 100);
        assert_eq!(d.coverage(Bounds { left: -960, ..d }), 50);
        assert_eq!(d.coverage(Bounds { right: -40, ..d }), 97);
        assert_eq!(d.coverage(Bounds { right: -38, ..d }), 98);
        assert_eq!(
            d.coverage(Bounds {
                left: 0,
                right: 1920,
                ..d
            }),
            0
        );
        assert_eq!(Bounds::default().coverage(d), 0);
    }
    #[test]
    fn uninterrupted_match_never_pulses_and_brief_losses_are_absorbed() {
        let t = Instant::now();
        let mut g = Gate::default();
        let s = Settings::default();
        let at = |i| t + Duration::from_millis(i);
        g.update(t, Some(focus(0)), &s);
        assert_eq!(g.deadline(&s), Some(at(1200)));
        g.update(at(1199), Some(focus(0)), &s);
        assert!(g.active.is_none());
        for i in [1200, 1300, 2200, 8000] {
            g.update(at(i), Some(focus(0)), &s);
            assert_eq!(g.active, Some(focus(0)));
        }
        g.update(at(8100), None, &s);
        assert!(g.holding());
        g.update(at(8499), Some(focus(0)), &s);
        assert_eq!(g.active, Some(focus(0)));
        g.update(at(8500), None, &s);
        g.update(at(8900), None, &s);
        assert!(g.active.is_none() && !g.holding());
    }
    #[test]
    fn moving_game_or_switching_process_restarts_candidate() {
        let mut g = Gate::default();
        let s = Settings::default();
        let t = Instant::now();
        g.update(t, Some(focus(0)), &s);
        g.update(t + Duration::from_secs(1), Some(focus(1)), &s);
        g.update(t + Duration::from_secs(2), Some(focus(1)), &s);
        assert!(g.waiting() && g.active.is_none());
        g.update(t + Duration::from_secs(3), Some(focus(1)), &s);
        assert_eq!(g.active, Some(focus(1)));
        g.update(
            t + Duration::from_secs(4),
            Some(Focus {
                name: "other".into(),
                display: 1,
            }),
            &s,
        );
        assert!(g.waiting() && g.active.is_none());
    }
    #[test]
    fn no_delay_is_immediate() {
        let s = Settings {
            trigger_delay_ms: 0,
            release_delay_ms: 0,
            ..Settings::default()
        };
        let mut g = Gate::default();
        let t = Instant::now();
        g.update(t, Some(focus(0)), &s);
        assert!(g.active.is_some());
        g.update(t, None, &s);
        assert!(g.active.is_none());
    }
    #[test]
    fn never_dim_focus_or_protected_displays() {
        let ds = [
            Display {
                primary: true,
                ..Display::default()
            },
            Display::default(),
            Display::default(),
        ];
        let mut s = Settings::default();
        assert_eq!(target(&s, &ds, &focus(1), 0, None), 0);
        s.any_display = true;
        assert_eq!(target(&s, &ds, &focus(1), 0, None), 70);
        assert_eq!(target(&s, &ds, &focus(1), 1, None), 0);
        s.reveal_under_cursor = true;
        assert_eq!(target(&s, &ds, &focus(1), 2, Some(2)), 0);
    }
    #[test]
    fn repeated_samples_do_not_extend_fades_and_reversals_are_continuous() {
        let t = Instant::now();
        let mut f = Fade::clear(t);
        f.set(80, 1000, t);
        let half = t + Duration::from_millis(500);
        f.set(80, 1000, half);
        assert_eq!(f.value(half), 102);
        assert_eq!(f.value(t + Duration::from_secs(1)), 204);
        f.set(0, 250, half);
        assert_eq!(f.value(half), 102);
        assert_eq!(f.value(half + Duration::from_millis(250)), 0);
        f.set(70, 0, half);
        assert_eq!(f.value(half), 179);
        f.set(0, 0, half);
        assert_eq!(f.value(half), 0);
    }
}
