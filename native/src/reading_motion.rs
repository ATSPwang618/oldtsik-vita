//! Presentation-only NVL motion; never serialized into story or saves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interaction {
    pub pc: usize,
    pub paragraphs: usize,
    pub page: usize,
    pub latest_start: usize,
}
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub active_alpha: i32,
    pub active_offset: i32,
    pub page_alpha: i32,
    pub previous_alpha: i32,
    pub previous_rows: Option<(usize, usize)>,
}
impl Frame {
    pub fn settled() -> Self {
        Self {
            active_alpha: 255,
            active_offset: 0,
            page_alpha: 255,
            previous_alpha: 128,
            previous_rows: None,
        }
    }
}
#[derive(Default)]
pub struct Motion {
    last: Option<Interaction>,
    started: u32,
    duration: u32,
    append: bool,
    previous_rows: Option<(usize, usize)>,
    previous_from: i32,
}
impl Motion {
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    pub fn sample(&mut self, interaction: Interaction, now: u32, enabled: bool) -> Frame {
        if self.last != Some(interaction) {
            let current = self.frame(now);
            let previous = self.last;
            self.append = previous.is_some_and(|old| {
                interaction.pc > old.pc
                    && interaction.paragraphs == old.paragraphs + 1
                    && interaction.page == old.page
                    && interaction.latest_start >= old.latest_start
            });
            self.previous_rows = previous
                .filter(|_| self.append)
                .map(|old| (old.latest_start, interaction.latest_start));
            self.previous_from = current.active_alpha;
            self.duration =
                if previous.is_none() || previous.is_some_and(|old| interaction.pc < old.pc) {
                    0
                } else if self.append {
                    180
                } else {
                    220
                };
            self.started = now;
            self.last = Some(interaction);
        }
        if !enabled {
            self.duration = 0;
        }
        self.frame(now)
    }
    fn frame(&self, now: u32) -> Frame {
        if self.duration == 0 || now.wrapping_sub(self.started) >= self.duration {
            return Frame::settled();
        }
        let t = f64::from(now.wrapping_sub(self.started)) / f64::from(self.duration);
        let p = t * t * (3.0 - 2.0 * t);
        let alpha = (192.0 + 63.0 * p).round() as i32;
        Frame {
            active_alpha: if self.append { alpha } else { 255 },
            active_offset: if self.append {
                (2.0 * (1.0 - p)).round() as i32
            } else {
                0
            },
            page_alpha: if self.append { 255 } else { alpha },
            previous_alpha: (f64::from(self.previous_from)
                + f64::from(128 - self.previous_from) * p)
                .round() as i32,
            previous_rows: self.previous_rows,
        }
    }
}
