//! Shared moonlit materials for SDL interiors. No extra render targets or blur.
use crate::{
    app::App,
    ui::{Page, Rect},
};
pub(super) const INK: (i32, i32, i32) = (22, 43, 70);
pub(super) const QUIET_INK: (i32, i32, i32) = (61, 84, 111);
const SURFACE: (i32, i32, i32, i32) = (19, 41, 68, 255);
const EDGE: (i32, i32, i32, i32) = (91, 124, 165, 155);
const MOON: (i32, i32, i32, i32) = (232, 241, 252, 255);
const SELECTED: (i32, i32, i32, i32) = (221, 234, 255, 255);

pub(super) fn interior(page: Page) -> bool {
    !matches!(
        page,
        Page::Title | Page::Reading | Page::Viewer | Page::Confirm
    )
}

impl App {
    /// Group scanlines with identical insets to limit draw calls on handheld.
    pub(super) fn moon_round(&self, rect: Rect, radius: i32, color: (i32, i32, i32, i32)) {
        let radius = radius.min(rect.w / 2).min(rect.h / 2).max(0);
        let inset = |y: i32| {
            let twice = 2 * radius - 1 - 2 * y;
            (0..radius)
                .find(|&x| {
                    let dx = 2 * radius - 1 - 2 * x;
                    dx * dx + twice * twice <= 4 * radius * radius
                })
                .unwrap_or(radius)
        };
        let mut y = 0;
        while y < radius {
            let left = inset(y);
            let mut end = y + 1;
            while end < radius && inset(end) == left {
                end += 1;
            }
            self.media
                .rect(rect.x + left, rect.y + y, rect.w - 2 * left, end - y, color);
            self.media.rect(
                rect.x + left,
                rect.y + rect.h - end,
                rect.w - 2 * left,
                end - y,
                color,
            );
            y = end;
        }
        if rect.h > 2 * radius {
            self.media
                .rect(rect.x, rect.y + radius, rect.w, rect.h - 2 * radius, color);
        }
    }
    pub(super) fn moon_panel(&self, r: Rect, radius: i32) {
        self.moon_round(r, radius, SURFACE);
        self.media.line(r.x + radius, r.y, r.w - 2 * radius, EDGE);
    }
    pub(super) fn moon_card_focus(&self, r: Rect) {
        self.moon_round(r, 12, SELECTED);
        self.moon_round(
            Rect {
                x: r.x + 2,
                y: r.y + 2,
                w: r.w - 4,
                h: r.h - 4,
            },
            10,
            (31, 66, 104, 255),
        );
    }
    pub(super) fn moon_focus(&self, r: Rect) {
        self.moon_round(r, 9, SELECTED);
    }
    pub(super) fn moon_footer(&self) {
        self.moon_round(
            Rect {
                x: 28,
                y: 500,
                w: 904,
                h: 42,
            },
            16,
            MOON,
        );
    }
    pub(super) fn moon_footer_focus(&self, r: Rect) {
        self.moon_round(r, 9, (190, 211, 239, 255));
    }
}
