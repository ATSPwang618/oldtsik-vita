//! Locally prepared Eclipse title art with bounded, handheld-scale sky effects.
use crate::app::App;
use std::cell::Cell;

const ECLIPSE: &str = "gui/eclipse.png";
const CORONA: &str = "gui/title-handheld-corona.png";
const NORMAL: &str = "gui/title.png";

pub(super) struct TitleArt {
    available: bool,
    corona: bool,
    started: Cell<Option<u32>>,
}

impl TitleArt {
    pub fn new(data: &crate::pak::Data) -> Self {
        Self {
            available: data.has(ECLIPSE),
            corona: data.has(CORONA),
            started: Cell::new(None),
        }
    }

    pub fn reset(&self) {
        self.started.set(None);
    }
}

fn title_movie_kind(motion: bool, unlocked: bool) -> Option<i32> {
    motion.then_some(i32::from(unlocked))
}

impl App {
    pub(super) fn render_title_art(&self) -> Result<(), String> {
        let art = &self.title_art;
        let unlocked = art.available && self.vm.gate("is_tsukishoku_unlocked");
        if let Some(kind) = title_movie_kind(self.preferences.motion && !self.suspended(), unlocked)
        {
            if self.media.title_movie(kind) {
                art.reset();
                return Ok(());
            }
        } else {
            self.media.stop_title_movie();
        }
        if !art.available || !self.vm.gate("is_tsukishoku_unlocked") {
            art.reset();
            self.image(NORMAL, 0, 0, 960, 544, 0);
            return Ok(());
        }
        if !self.preferences.motion {
            art.reset();
            self.image(ECLIPSE, 0, 0, 960, 544, 0);
            return Ok(());
        }
        let now = self.media.ticks();
        let start = art.started.get().unwrap_or(now);
        art.started.set(Some(start));
        self.draw_eclipse_title(now.wrapping_sub(start))
    }

    fn draw_eclipse_title(&self, ms: u32) -> Result<(), String> {
        self.image(ECLIPSE, 0, 0, 960, 544, 0);
        // The small header gets eight subtle glints. No particle texture,
        // random allocation or per-frame asset lookup is needed on Vita.
        for (i, (x, y)) in [
            (343, 35),
            (375, 53),
            (409, 23),
            (365, 108),
            (561, 35),
            (584, 69),
            (611, 31),
            (568, 105),
        ]
        .into_iter()
        .enumerate()
        {
            let phase = ((ms % 5200 + 613 * i as u32) % 5200) as f64 / 5200.0;
            let alpha = (90.0 * (std::f64::consts::PI * phase).sin().powi(4)).round() as i32;
            if alpha > 1 {
                self.media.rect(x - 1, y, 3, 1, (174, 218, 253, alpha / 2));
                self.media.rect(x, y - 1, 1, 3, (196, 230, 255, alpha));
            }
        }
        if ms >= 3200 {
            let elapsed = ms - 3200;
            let p = f64::from(elapsed % 7800) / 860.0;
            if p < 1.0 {
                let (x0, y0, dx, dy) = if (elapsed / 7800).is_multiple_of(2) {
                    (422.0, 17.0, -89.0, 47.0)
                } else {
                    (631.0, 23.0, -61.0, 49.0)
                };
                let alpha = 128.0 * (std::f64::consts::PI * p).sin();
                for i in 0..10 {
                    let t = p - f64::from(i) * 0.016;
                    if t >= 0.0 {
                        self.media.rect(
                            (x0 + t * dx).round() as i32,
                            (y0 + t * dy).round() as i32,
                            2,
                            1,
                            (155, 222, 250, (alpha * f64::from(10 - i) / 10.0) as i32),
                        );
                    }
                }
            }
        }
        if self.title_art.corona {
            let phase = f64::from(ms % 10_000) / 5000.0;
            let alpha = (255.0 * (0.14 + 0.12 * (1.0 - (phase - 1.0).abs()))).round() as i32;
            // Place around the locally cropped moon, and stay above the menu.
            self.media.clip(true, 0, 0, 960, 405);
            let result = self
                .media
                .image(&self.path(CORONA), 225, 18, 510, 510, alpha, 0);
            self.media.clip(false, 0, 0, 960, 544);
            result?;
        }
        Ok(())
    }

    #[cfg(feature = "test-input")]
    pub fn test_draw_eclipse_title_at(&self, ms: u32) -> Result<(), String> {
        self.draw_eclipse_title(ms)
    }
}

#[cfg(test)]
mod video_policy_tests {
    use super::title_movie_kind;
    #[test]
    fn video_is_only_requested_when_motion_is_enabled_and_uses_the_unlock_gate() {
        assert_eq!(title_movie_kind(false, false), None);
        assert_eq!(title_movie_kind(false, true), None);
        assert_eq!(title_movie_kind(true, false), Some(0));
        assert_eq!(title_movie_kind(true, true), Some(1));
    }
}
