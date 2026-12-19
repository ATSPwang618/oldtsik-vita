use crate::{
    app::App,
    fusion_style::{INK, QUIET_INK},
    render::{SILVER, WHITE},
    ui::{FocusZone, Input, Rect},
};
const SEEK: Rect = Rect {
    x: 591,
    y: 345,
    w: 304,
    h: 24,
};
const VOLUME: Rect = Rect {
    x: 620,
    y: 453,
    w: 229,
    h: 42,
};
const TRANSPORT: [usize; 4] = [11, 10, 13, 12];
fn song(i: usize) -> Rect {
    Rect {
        x: 39,
        y: 86 + i as i32 * 40,
        w: 492,
        h: 37,
    }
}
fn control(i: usize) -> Rect {
    let (x, w) = [(606, 60), (678, 70), (754, 56), (822, 60)][i];
    Rect {
        x,
        y: 388,
        w,
        h: 54,
    }
}

#[derive(Clone, Copy)]
enum Icon {
    Previous,
    Play,
    Pause,
    Stop,
    Next,
    Speaker(bool),
}

type Paint = (i32, i32, i32, i32);
const ICON_INK: Paint = (232, 244, 255, 255);
const DEEP_BLUE: Paint = (13, 39, 79, 255);
const SLIDER_TRACK: Paint = (181, 209, 244, 102);

fn slider_fraction(r: Rect, x: i32) -> f64 {
    f64::from(x - r.x).clamp(0.0, f64::from(r.w - 1)) / f64::from(r.w - 1)
}

fn stamp(secs: f64) -> String {
    let n = secs.max(0.0) as u32;
    format!("{:02}:{:02}", n / 60, n % 60)
}
impl App {
    pub(super) fn music_vertical(&mut self, input: Input) {
        let f = self.ui.focus;
        if self.ui.focus_zone == FocusZone::Back {
            if input == Input::Down {
                self.ui.focus_zone = FocusZone::Content;
                self.ui.focus = f.min(15);
            }
            return;
        }
        self.ui.focus = match (f, input) {
            (0 | 14, Input::Up) => {
                self.ui.focus_zone = FocusZone::Back;
                f
            }
            (1..=9, Input::Up) => f - 1,
            (0..=8, Input::Down) => f + 1,
            (10..=13, Input::Up) => 14,
            (10..=13, Input::Down) => 15,
            (14, Input::Down) | (15, Input::Up) => 10,
            _ => f,
        };
    }

    pub(super) fn music_horizontal(&mut self, d: i32) {
        if self.ui.focus_zone == FocusZone::Back {
            if d > 0 {
                self.ui.focus_zone = FocusZone::Content;
                self.ui.focus = 14;
            }
            return;
        }
        match self.ui.focus {
            0..=9 if d > 0 => self.ui.focus = 10,
            10..=13 => {
                let i = TRANSPORT
                    .iter()
                    .position(|&id| id == self.ui.focus)
                    .unwrap();
                let next = i as i32 + d;
                if next < 0 {
                    self.ui.focus = self.track;
                } else if let Some(&id) = TRANSPORT.get(next as usize) {
                    self.ui.focus = id;
                }
            }
            14 => {
                let target = (self.media.music_position() + d as f64 * 10.0).max(0.0);
                let max = self
                    .media
                    .music_duration()
                    .map_or(target, |duration| (duration - 0.05).max(0.0));
                self.music_seek(target.min(max));
            }
            15 => {
                self.preferences.volume[1] = (self.preferences.volume[1] + d * 5).clamp(0, 100);
                self.apply_preferences();
            }
            _ => {}
        }
    }

    pub fn music_touch(&mut self, x: i32, y: i32) -> Result<(), String> {
        if crate::ui::INTERIOR_BACK.contains(x, y) {
            return self.input(Input::Back);
        }
        self.ui.focus_zone = FocusZone::Content;
        if let Some(i) = (0..10).find(|&i| song(i).contains(x, y)) {
            self.ui.focus = i;
            return self.input(Input::Confirm);
        }
        if let Some(i) = (0..4).find(|&i| control(i).contains(x, y)) {
            self.ui.focus = TRANSPORT[i];
            return self.input(Input::Confirm);
        }
        if SEEK.contains(x, y) {
            self.ui.focus = 14;
            if let Some(d) = self.media.music_duration() {
                self.music_seek(d * slider_fraction(SEEK, x).min(0.999));
            }
        }
        if VOLUME.contains(x, y) {
            self.ui.focus = 15;
            self.preferences.volume[1] = (slider_fraction(VOLUME, x) * 100.0).round() as i32;
            self.apply_preferences();
        }
        Ok(())
    }
    pub(super) fn music_seek(&mut self, seconds: f64) {
        self.status = match self.media.seek_music(seconds) {
            Ok(()) => String::new(),
            Err(e) => format!("{}: {e}", self.tr("無法定位音樂", "Cannot seek music")),
        };
    }
    pub(super) fn music_meta(&self, i: usize, field: usize) -> &str {
        self.program.metadata["OST_TRACKS"]
            .get(i)
            .and_then(|track| track.get(field))
            .and_then(|s| s.as_str())
            .unwrap_or("")
    }
    pub(super) fn render_music(&self) {
        self.interior_header(self.tr("音樂鑑賞", "Music room"));
        self.media.text(
            self.tr("2000 原版原聲帶 · KATE", "2000 ORIGINAL SOUNDTRACK · KATE"),
            257,
            41,
            15,
            0,
            SILVER,
        );
        self.moon_panel(
            Rect {
                x: 31,
                y: 80,
                w: 508,
                h: 408,
            },
            14,
        );
        self.moon_panel(
            Rect {
                x: 560,
                y: 80,
                w: 367,
                h: 415,
            },
            16,
        );
        let active = self.media.music_active();
        let duration = self.media.music_duration();
        for i in 0..10 {
            let r = song(i);
            let playing = active && self.track == i;
            let focused = self.ui.focus_zone == FocusZone::Content && self.ui.focus == i;
            let primary_ink = if focused { INK } else { WHITE };
            let secondary_ink = if focused { QUIET_INK } else { SILVER };
            if focused {
                self.moon_focus(r);
            } else if playing {
                self.media.rect(r.x, r.y, r.w, r.h, (166, 204, 250, 29));
            }
            self.media.text(
                &format!("{:02}", i + 1),
                r.x + 12,
                r.y + 10,
                16,
                0,
                secondary_ink,
            );
            let zh = self.music_meta(i, 1);
            let en = self.music_meta(i, 2);
            let (primary, alternate) = if self.preferences.english {
                (en, zh)
            } else {
                (zh, en)
            };
            let primary = self.ellipsize(primary, 212, 17, 0);
            self.media
                .text(&primary, r.x + 55, r.y + 2, 17, 0, primary_ink);
            let offset = self.media.width(&primary, 17, 0) + 70;
            self.media.text(
                &self.ellipsize(alternate, 389 - offset, 14, 0),
                r.x + offset,
                r.y + 5,
                14,
                0,
                secondary_ink,
            );
            self.media.text(
                &self.ellipsize(
                    self.music_meta(i, if self.preferences.english { 4 } else { 3 }),
                    333,
                    13,
                    0,
                ),
                r.x + 55,
                r.y + 21,
                13,
                0,
                secondary_ink,
            );
            if playing {
                self.media.text(
                    if self.paused {
                        self.tr("已暫停", "Paused")
                    } else {
                        self.tr("播放中", "Playing")
                    },
                    r.x + 399,
                    r.y + 10,
                    14,
                    0,
                    primary_ink,
                );
            }
        }
        self.moon_card_focus(Rect {
            x: 666,
            y: 105,
            w: 154,
            h: 154,
        });
        if self
            .media
            .image(&self.path("gui/title.png"), 672, 111, 142, 142, 255, 2)
            .is_err()
        {
            self.draw_vinyl(743, 182, 67, active && !self.paused);
        }
        let i = self.track.min(9);
        self.music_center(
            &format!("TRACK {:02}   /   2000 OST", i + 1),
            271,
            13,
            SILVER,
        );
        self.music_center(
            self.music_meta(i, if self.preferences.english { 2 } else { 1 }),
            289,
            22,
            WHITE,
        );
        self.music_center(
            self.music_meta(i, if self.preferences.english { 4 } else { 3 }),
            318,
            14,
            SILVER,
        );
        let position = if active {
            self.media.music_position().max(0.0)
        } else {
            0.0
        };
        let progress = duration.map_or(0.0, |d| (position / d).clamp(0.0, 1.0));
        self.music_slider(
            SEEK,
            progress,
            self.ui.focus_zone == FocusZone::Content && self.ui.focus == 14,
            duration.is_some(),
        );
        self.media
            .text(&stamp(position), SEEK.x, 368, 14, 0, SILVER);
        let end = duration.map_or_else(|| "--:--".to_owned(), stamp);
        self.media.text(
            &end,
            SEEK.x + SEEK.w - self.media.width(&end, 14, 0),
            368,
            14,
            0,
            SILVER,
        );

        let icons = [
            Icon::Previous,
            if active && !self.paused {
                Icon::Pause
            } else {
                Icon::Play
            },
            Icon::Stop,
            Icon::Next,
        ];
        for (j, (id, icon)) in TRANSPORT.into_iter().zip(icons).enumerate() {
            let r = control(j);
            let (cx, cy) = (r.x + r.w / 2, r.y + r.h / 2);
            let focused = self.ui.focus == id;
            if j == 1 {
                if focused {
                    self.music_disc(cx, cy, 26, (159, 213, 252, 128));
                }
                self.music_disc(
                    cx,
                    cy,
                    21,
                    if focused {
                        ICON_INK
                    } else {
                        (197, 224, 247, 255)
                    },
                );
                self.music_icon(cx, cy, icon, DEEP_BLUE);
            } else {
                if focused {
                    self.music_disc(cx, cy, 22, (165, 210, 251, 167));
                    self.music_disc(cx, cy, 20, DEEP_BLUE);
                }
                self.music_icon(cx, cy, icon, ICON_INK);
            }
        }

        let cy = VOLUME.y + VOLUME.h / 2;
        self.music_icon(
            598,
            cy,
            Icon::Speaker(self.preferences.muted[1] || self.preferences.volume[1] == 0),
            ICON_INK,
        );
        self.music_slider(
            VOLUME,
            f64::from(self.preferences.volume[1]) / 100.0,
            self.ui.focus == 15,
            !self.preferences.muted[1],
        );
        let volume = format!("{}%", self.preferences.volume[1]);
        self.media.text(
            &volume,
            SEEK.x + SEEK.w - self.media.width(&volume, 14, 0),
            cy - 9,
            14,
            0,
            SILVER,
        );
    }
    fn music_center(&self, s: &str, y: i32, size: i32, tint: (i32, i32, i32)) {
        let label = self.ellipsize(s, 331, size, 0);
        let width = self.media.width(&label, size, 0);
        self.media.text(&label, 743 - width / 2, y, size, 0, tint);
    }
    fn music_slider(&self, r: Rect, amount: f64, focus: bool, enabled: bool) {
        let cy = r.y + r.h / 2;
        let fill = (amount * f64::from(r.w - 1)).round() as i32;
        let knob = r.x + fill;
        let accent = if enabled {
            (171, 222, 252, 255)
        } else {
            (145, 177, 214, 220)
        };
        self.media.rect(r.x, cy - 1, r.w, 2, SLIDER_TRACK);
        if fill > 0 {
            self.media.rect(r.x, cy - 1, fill, 2, accent);
        }
        if focus {
            self.music_disc(knob, cy, 9, (147, 204, 250, 118));
        }
        self.music_disc(
            knob,
            cy,
            if focus { 5 } else { 4 },
            if focus { ICON_INK } else { accent },
        );
    }
    fn music_disc(&self, x: i32, y: i32, radius: i32, tint: Paint) {
        for dy in -radius..=radius {
            let dx = f64::from(radius * radius - dy * dy).sqrt() as i32;
            self.media.line(x - dx, y + dy, 2 * dx, tint);
        }
    }
    fn music_icon(&self, x: i32, y: i32, icon: Icon, tint: Paint) {
        let rect = |dx, dy, w, h| self.media.rect(x + dx, y + dy, w, h, tint);
        let triangle = |dx, half_height: i32, right| {
            for dy in -half_height..=half_height {
                let span = (half_height - dy.abs()) * 3 / 2 + 1;
                rect(dx + if right { 0 } else { -span + 1 }, dy, span, 1);
            }
        };
        match icon {
            Icon::Previous => {
                rect(-10, -7, 2, 15);
                triangle(6, 7, false);
            }
            Icon::Play => triangle(-5, 9, true),
            Icon::Pause => {
                rect(-6, -8, 4, 17);
                rect(3, -8, 4, 17);
            }
            Icon::Stop => rect(-7, -7, 15, 15),
            Icon::Next => {
                triangle(-6, 7, true);
                rect(9, -7, 2, 15);
            }
            Icon::Speaker(muted) => {
                rect(-9, -3, 4, 7);
                for dx in 0..=6 {
                    rect(-5 + dx, -(3 + dx / 2), 1, 7 + dx);
                }
                for dy in -5_i32..=5 {
                    if muted {
                        if dy.abs() <= 3 {
                            rect(7 + dy, dy, 2, 1);
                            rect(7 - dy, dy, 2, 1);
                        }
                    } else {
                        rect(9 - dy.abs() / 2, dy, 2, 1);
                    }
                }
            }
        }
    }
    fn draw_vinyl(&self, cx: i32, cy: i32, r: i32, playing: bool) {
        self.media.record(cx, cy, r);
        let angle = if playing && self.preferences.motion {
            f64::from(self.media.ticks() % 2400) * std::f64::consts::TAU / 2400.0
        } else {
            0.8
        };
        for i in 0..29 {
            let a = angle + f64::from(i) * 0.018;
            for (rad, tint) in [
                (r - 8, (129, 183, 229, 158)),
                (r - 13, (103, 166, 219, 115)),
                (r - 24, (68, 132, 192, 94)),
            ] {
                self.media.rect(
                    cx + (a.cos() * f64::from(rad)).round() as i32,
                    cy + (a.sin() * f64::from(rad)).round() as i32,
                    2,
                    2,
                    tint,
                );
            }
        }
    }
}

/// Mirrors the reference sound-test session: gameplay restores loops/pause flags;
/// title returns are handled by the title-music policy in App. Never serialized into saves.
pub(super) struct Session {
    music: Option<String>,
    music_paused: bool,
    ambient_paused: bool,
}
impl App {
    #[cfg(feature = "test-input")]
    pub fn test_open_music(&mut self) {
        self.open_music();
    }

    pub(super) fn open_music(&mut self) {
        if self.ui.reading_context() && self.music_session.is_none() {
            self.music_session = Some(Session {
                music: self.media.music_path(),
                music_paused: self.media.music_paused(),
                ambient_paused: self.media.ambient_paused(),
            });
            if self.media.ambient_active() {
                self.media.pause_ambient(true);
            }
        }
        self.paused = self.media.music_paused();
        if let Some(path) = self.media.music_path() {
            if let Some(index) = self
                .tracks
                .iter()
                .position(|id| self.audio_path(id).as_deref() == Some(path.as_str()))
            {
                self.track = index;
            }
        }
        self.ui.open(crate::ui::Page::Music);
    }
    pub(super) fn leave_music(&mut self) {
        let Some(session) = self.music_session.take() else {
            return;
        };
        self.media.pause_ambient(session.ambient_paused);
        if let Some(path) = session.music {
            if self.media.music_path().as_deref() != Some(path.as_str()) {
                if let Err(error) = self.media.music(&path, 600) {
                    // Never leak the unrelated preview into the resumed story.
                    let _ = self.media.music("", 0);
                    self.status = format!(
                        "{}: {error}",
                        self.tr("無法恢復音樂", "Cannot restore music")
                    );
                }
            }
            self.media
                .audio(if session.music_paused { 2 } else { 3 }, 0.0);
        } else {
            self.media.audio(3, 0.0);
            if self.media.music_active() {
                let _ = self.media.music("", 500);
            }
        }
        self.paused = self.media.music_paused();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transport_controls_fit_large_touch_targets_between_sliders() {
        assert_eq!(TRANSPORT, [11, 10, 13, 12]);
        assert_eq!(slider_fraction(SEEK, SEEK.x), 0.0);
        assert_eq!(slider_fraction(VOLUME, VOLUME.x + VOLUME.w - 1), 1.0);
        let primary = control(1);
        assert!(primary.w > control(0).w);
        for i in 0..TRANSPORT.len() {
            let r = control(i);
            assert!(r.w >= 44 && r.h >= 44);
            assert!(r.y > SEEK.y + SEEK.h && r.y + r.h < VOLUME.y);
            if i > 0 {
                let last = control(i - 1);
                assert!(last.x + last.w <= r.x);
            }
        }
    }
}
