use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Page {
    Title,
    Reading,
    Pause,
    Extras,
    Settings,
    Save,
    Load,
    Chart,
    ChartDetail,
    Gallery,
    Viewer,
    Music,
    History,
    Affection,
    Help,
    About,
    Data,
    Confirm,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Rollback,
    SwipeRight,
    Up,
    Down,
    Left,
    Right,
    Confirm,
    Back,
    Start,
    L,
    R,
    Auto,
    Skip,
    History,
    Quit,
    QuickSave,
    QuickLoad,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FocusZone {
    #[default]
    Content,
    Tabs,
    Pagination {
        next: bool,
    },
    Back,
}
#[derive(Clone, Debug)]
pub struct Ui {
    pub page: Page,
    pub focus: usize,
    pub tab: usize,
    pub slot_page: usize,
    pub focus_zone: FocusZone,
    stack: Vec<(Page, usize, usize, usize, FocusZone)>,
}
impl Default for Ui {
    fn default() -> Self {
        Self {
            page: Page::Title,
            focus: 0,
            tab: 0,
            slot_page: 0,
            focus_zone: FocusZone::Content,
            stack: Vec::new(),
        }
    }
}
impl Ui {
    pub fn open(&mut self, page: Page) {
        self.stack.push((
            self.page,
            self.focus,
            self.tab,
            self.slot_page,
            self.focus_zone,
        ));
        self.page = page;
        self.focus = 0;
        self.tab = 0;
        self.slot_page = 0;
        self.focus_zone = FocusZone::Content;
    }
    pub fn back(&mut self) {
        if let Some((p, f, t, s, zone)) = self.stack.pop() {
            self.page = p;
            self.focus = f;
            self.tab = t;
            self.slot_page = s;
            self.focus_zone = zone;
        } else {
            self.page = Page::Title;
            self.focus = 0;
            self.focus_zone = FocusZone::Content;
        }
    }
    pub fn reset(&mut self, page: Page) {
        self.stack.clear();
        self.page = page;
        self.focus = 0;
        self.tab = 0;
        self.slot_page = 0;
        self.focus_zone = FocusZone::Content;
    }
    pub fn reading_context(&self) -> bool {
        self.page == Page::Reading
            || self
                .stack
                .iter()
                .any(|(page, _, _, _, _)| *page == Page::Reading)
    }
    pub fn input(&mut self, i: Input, count: usize) {
        match i {
            Input::Down => {
                self.focus = if count == 0 {
                    0
                } else {
                    (self.focus + 1) % count
                }
            }
            Input::Up => {
                self.focus = if count == 0 {
                    0
                } else {
                    (self.focus + count - 1) % count
                }
            }
            Input::Back => self.back(),
            _ => {}
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
impl Rect {
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}
pub fn title_rect(index: usize) -> Rect {
    Rect {
        x: 198 + (index % 4) as i32 * 141,
        y: 412 + (index / 4) as i32 * 35,
        w: 139,
        h: 34,
    }
}

#[cfg(feature = "frontend")]
pub(crate) fn title_hit(x: i32, y: i32) -> Option<usize> {
    (0..8).find(|&i| title_rect(i).contains(x, y))
}

pub fn save_rect(index: usize) -> Rect {
    Rect {
        x: 116 + (index % 2) as i32 * 388,
        y: 110 + (index / 2) as i32 * 174,
        w: 340,
        h: 146,
    }
}
/// Pause has a separate context column; generic lists keep their full-width rows.
pub fn menu_row_rect(page: Page, index: usize) -> Rect {
    if page == Page::Pause {
        Rect {
            x: 44,
            y: 104 + index as i32 * 46,
            w: 478,
            h: 42,
        }
    } else {
        list_rect(index)
    }
}
pub fn list_rect(index: usize) -> Rect {
    Rect {
        x: 84,
        y: 92 + index as i32 * 42,
        w: 792,
        h: 40,
    }
}
#[derive(Default)]
pub struct Repeat {
    held: Option<Input>,
    next: u32,
}
impl Repeat {
    pub fn sample(&mut self, input: Option<Input>, now: u32) -> Option<Input> {
        if self.held != input {
            self.held = input;
            self.next = now + 350;
            return input;
        }
        if input.is_some_and(|i| matches!(i, Input::Up | Input::Down | Input::Left | Input::Right))
            && now >= self.next
        {
            self.next = now + 100;
            input
        } else {
            None
        }
    }
}

pub const GALLERY_COLUMNS: usize = 3;
pub const GALLERY_PAGE_SIZE: usize = GALLERY_COLUMNS * 2;
#[cfg(feature = "frontend")]
const GALLERY_CAPTION_HEIGHT: i32 = 28;

pub fn gallery_rect(index: usize) -> Rect {
    Rect {
        x: 46 + (index % GALLERY_COLUMNS) as i32 * 296,
        y: 132 + (index / GALLERY_COLUMNS) as i32 * 180,
        w: 276,
        h: 166,
    }
}
#[cfg(feature = "frontend")]
pub(crate) fn gallery_art_rect(index: usize) -> Rect {
    let card = gallery_rect(index);
    Rect {
        h: card.h - GALLERY_CAPTION_HEIGHT,
        ..card
    }
}
pub(crate) const GALLERY_CATEGORY_BAR: Rect = Rect {
    x: 42,
    y: 86,
    w: 875,
    h: 32,
};
pub fn gallery_category_rect(index: usize) -> Rect {
    let w = GALLERY_CATEGORY_BAR.w / 7;
    Rect {
        x: GALLERY_CATEGORY_BAR.x + index as i32 * w,
        w,
        ..GALLERY_CATEGORY_BAR
    }
}
pub(crate) const FOOTER_Y: i32 = 498;
pub const QUICK_SLOT_FOCUS: usize = 4;

pub fn gallery_page_rect(next: bool) -> Rect {
    Rect {
        x: if next { 806 } else { 688 },
        y: FOOTER_Y,
        w: 106,
        h: 544 - FOOTER_Y,
    }
}
pub fn quick_slot_rect() -> Rect {
    Rect {
        x: 750,
        y: FOOTER_Y,
        w: 162,
        h: 544 - FOOTER_Y,
    }
}
pub fn viewer_button_rect(index: usize) -> Rect {
    Rect {
        x: index as i32 * 192,
        y: 500,
        w: 192,
        h: 44,
    }
}

pub fn viewer_variant_rect(index: usize) -> Rect {
    Rect {
        x: 760 + index as i32 * 42,
        y: 450,
        w: 40,
        h: 44,
    }
}

pub fn chart_detail_tab_rect(index: usize) -> Rect {
    Rect {
        x: 46 + index as i32 * 292,
        y: 76,
        w: 292,
        h: 36,
    }
}
pub fn chart_jump_rect() -> Rect {
    Rect {
        x: 46,
        y: 451,
        w: 868,
        h: 44,
    }
}
pub fn chart_link_rect(index: usize) -> Rect {
    Rect {
        x: 54,
        y: 126 + index as i32 * 52,
        w: 852,
        h: 48,
    }
}

pub fn affection_tab_rect(i: usize) -> Rect {
    Rect {
        x: 46 + i as i32 * 434,
        y: 76,
        w: 434,
        h: 38,
    }
}
pub fn affection_hero_rect(i: usize) -> Rect {
    Rect {
        x: 46 + i as i32 * 174,
        y: 127,
        w: 174,
        h: 42,
    }
}
pub fn affection_ending_rect(i: usize) -> Rect {
    Rect {
        x: 360,
        y: 316 + i as i32 * 62,
        w: 548,
        h: 54,
    }
}
pub fn ending_row_rect(i: usize) -> Rect {
    Rect {
        x: 46,
        y: 121 + i as i32 * 52,
        w: 868,
        h: 48,
    }
}
pub fn ending_scroll_rect(down: bool) -> Rect {
    gallery_page_rect(down)
}

pub fn is_rightward_swipe(dx: i32, dy: i32) -> bool {
    dx >= 120 && dy.abs() <= 90
}

/// Shared rendering/touch bounds for interior back buttons and settings.
pub const DATA_VERIFY: Rect = Rect {
    x: 48,
    y: 133,
    w: 864,
    h: 64,
};
pub const INTERIOR_BACK: Rect = Rect {
    x: 32,
    y: 28,
    w: 44,
    h: 44,
};
pub const SETTINGS_ABOUT_TAB: usize = 5;
pub const SETTINGS_TAB_COUNT: usize = SETTINGS_ABOUT_TAB + 1;
const SETTINGS_TAB_WIDTH: i32 = 82;
pub const SETTINGS_TAB_BAR: Rect = Rect {
    x: 32,
    y: 92,
    w: 8 + SETTINGS_TAB_COUNT as i32 * SETTINGS_TAB_WIDTH,
    h: 48,
};
pub fn settings_tab_rect(index: usize) -> Rect {
    Rect {
        x: SETTINGS_TAB_BAR.x + 4 + index as i32 * SETTINGS_TAB_WIDTH,
        y: SETTINGS_TAB_BAR.y + 4,
        w: SETTINGS_TAB_WIDTH,
        h: SETTINGS_TAB_BAR.h - 8,
    }
}
pub fn settings_row_rect(index: usize) -> Rect {
    Rect {
        x: 32,
        y: 154 + index as i32 * 46,
        w: 452,
        h: 46,
    }
}
pub fn settings_slider_rect(index: usize) -> Rect {
    let row = settings_row_rect(index);
    Rect {
        x: 305,
        y: row.y + 5,
        w: 162,
        h: row.h - 10,
    }
}

pub const CONFIRM_PANEL: Rect = Rect {
    x: 269,
    y: 165,
    w: 422,
    h: 214,
};
/// Action 0 accepts on the right; action 1 goes back on the left.
pub fn confirm_rect(index: usize) -> Rect {
    Rect {
        x: if index == 0 { 486 } else { 297 },
        y: 303,
        w: 177,
        h: 48,
    }
}
