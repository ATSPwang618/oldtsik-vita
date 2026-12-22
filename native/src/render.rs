use crate::{
    app::{hex_color, App, SlotCard},
    fusion_style::{INK, QUIET_INK},
    ir::Op,
    text,
    ui::*,
    vm::Stage,
};
pub(super) const WHITE: (i32, i32, i32) = (239, 245, 255);
pub(super) const SILVER: (i32, i32, i32) = (186, 209, 235);

// A single size and true baseline for every footer label, number and notice.
const FOOTER_FONT: (i32, i32) = (18, 0);
const FOOTER_BASELINE: i32 = 527;
const FOOTER_ICON_Y: i32 = 509;
const TITLE_SCREEN_FACE: i32 = 7; // Jinwen W3-1, exclusively on the main title screen.

fn footer_navigation_label(pages: bool, next: bool, english: bool) -> &'static str {
    let labels = match (pages, english) {
        (true, false) => ["上一頁", "下一頁"],
        (true, true) => ["Prev", "Next"],
        (false, false) => ["向上", "向下"],
        (false, true) => ["Up", "Down"],
    };
    labels[usize::from(next)]
}

pub(super) struct ReadingLayout {
    source: Vec<String>,
    size: i32,
    face: i32,
    tracking: i32,
    pitch: i32,
    glyph_widths: std::collections::HashMap<char, i32>,
    lines: Vec<text::StyledLine>,
}

#[derive(Clone, Copy, Default)]
pub(super) struct NvlPage<'a> {
    pub source: &'a [String],
    pub index: usize,
}

const NVL_LEFT: i32 = 142;
const NVL_TOP: i32 = 72;
const NVL_WIDTH: i32 = 680;

struct NvlFrame {
    page: usize,
    pages: usize,
    // Pixel advance and baseline after the last visible, non-whitespace glyph.
    tail: Option<(i32, i32)>,
}

type NvlTransition<'a> = (NvlPage<'a>, NvlPage<'a>);

pub(super) struct PreviewLayout {
    key: (crate::localized_story::Language, bool, i32, i32, i32, i32),
    rows: Vec<(String, usize)>,
}

// The preview follows the same word and punctuation boundaries as story text.
// Keep the newest rows, including room for the live cursor at the end.
fn preview_rows(
    sample: [&str; 3],
    capacity: usize,
    advance: impl Fn(char) -> i32,
) -> Vec<(String, usize)> {
    let mut rows = Vec::new();
    for (i, line) in sample.into_iter().enumerate() {
        let width = if i == 2 { 346 } else { 370 };
        // Measure each glyph just once, not for every prefix tested by wrap().
        let mut widths = std::collections::HashMap::new();
        let total: i32 = line
            .chars()
            .map(|ch| *widths.entry(ch).or_insert_with(|| advance(ch)))
            .sum();
        if total <= width {
            rows.push((line.to_owned(), i));
        } else {
            let lines = text::wrap(line, width, |s| s.chars().map(|c| widths[&c]).sum());
            rows.extend(lines.into_iter().map(|s| (s, i)));
        }
    }
    rows.drain(..rows.len().saturating_sub(capacity));
    rows
}

impl App {
    pub(super) fn image(&self, relative: &str, x: i32, y: i32, w: i32, h: i32, mode: i32) {
        let result = self
            .media
            .image(&self.path(relative), x, y, w, h, 255, mode);
        if let Err(e) = result {
            *self.render_error.borrow_mut() = Some(e);
        }
    }
    fn footer(&self) {
        let page = self.ui.page;
        let ink = INK;
        let mut x = 42;
        let confirm = if self.preferences.circle_confirm {
            0
        } else {
            1
        };
        let back = 1 - confirm;
        self.moon_footer();
        let mut hint = |icons: &[i32], label: &str| {
            for &icon in icons {
                let w = if matches!(icon, 4 | 5) { 30 } else { 24 };
                if !self.media.button_icon(icon, x + w / 2, FOOTER_ICON_Y) {
                    let mark =
                        ["○", "×", "△", "□", "L", "R", "START", "SELECT", "＋"][icon as usize];
                    self.footer_text(mark, x + 3, ink);
                }
                x += w;
            }
            self.footer_text(label, x + 4, ink);
            x += self.footer_width(label) + 24;
        };
        let read_only = matches!(page, Page::Help | Page::About)
            || (page == Page::Settings && self.ui.tab == SETTINGS_ABOUT_TAB);
        if self.ui.focus_zone == FocusZone::Back {
            hint(&[confirm, back], self.tr("返回", "Back"));
        } else if !read_only {
            hint(
                &[confirm],
                match page {
                    _ if self.ui.focus_zone == FocusZone::Tabs => self.tr("確認", "Confirm"),
                    Page::Data => self.tr("校驗", "Verify"),
                    Page::Chart => self.tr("詳情", "Details"),
                    Page::Gallery => self.tr("查看", "View"),
                    _ => self.tr("確認", "Confirm"),
                },
            );
        }
        if self.ui.focus_zone != FocusZone::Back {
            hint(&[back], self.tr("返回", "Back"));
        }
        match page {
            Page::Gallery => hint(&[4, 5], self.tr("分類", "Category")),
            Page::Save | Page::Load | Page::Data => hint(&[4, 5], self.tr("翻頁", "Page")),
            Page::Settings | Page::Affection | Page::ChartDetail => {
                hint(&[4, 5], self.tr("切換", "Tab"))
            }
            Page::Chart => {
                hint(&[4, 5], self.tr("篩選", "Filter"));
                if self.ui.focus_zone != FocusZone::Back {
                    hint(&[2], self.tr("定位", "Locate"));
                }
            }
            Page::Music => hint(&[4, 5], self.tr("曲目／播放器", "Tracks / player")),
            _ => {}
        }
        let links = page == Page::ChartDetail && self.ui.tab == 2;
        let endings = page == Page::Affection && self.ui.tab == 1;
        let slots = matches!(page, Page::Save | Page::Load);
        let center = if page == Page::Gallery {
            let count = self.gallery.category(self.ui.tab).scenes.len();
            let current = self.ui.focus / GALLERY_PAGE_SIZE + 1;
            let pages = count.div_ceil(GALLERY_PAGE_SIZE).max(1);
            format!(
                "{} {current}/{pages}  ·  {count} {}",
                self.tr("頁", "Page"),
                self.tr("組插畫", "scenes")
            )
        } else if slots {
            format!("{} {} / 25", self.tr("頁", "Page"), self.ui.slot_page + 1)
        } else if links || endings {
            let count = if links {
                self.chart_detail_labels().len()
            } else {
                self.affection_labels().len()
            };
            if count == 0 {
                String::new()
            } else {
                format!("{} / {count}", self.ui.focus.min(count - 1) + 1)
            }
        } else {
            String::new()
        };
        if page == Page::Gallery || links || endings {
            for next in [false, true] {
                let label = self.tr(
                    footer_navigation_label(page == Page::Gallery, next, false),
                    footer_navigation_label(page == Page::Gallery, next, true),
                );
                self.footer_action(
                    gallery_page_rect(next),
                    label,
                    page == Page::Gallery && self.ui.focus_zone == (FocusZone::Pagination { next }),
                    Some(next),
                );
            }
        }
        if slots {
            self.footer_action(
                quick_slot_rect(),
                if page == Page::Save {
                    self.tr("快捷存檔", "Quick save")
                } else {
                    self.tr("快捷讀檔", "Quick load")
                },
                self.ui.focus == QUICK_SLOT_FOCUS,
                None,
            );
        }
        if slots
            && self.ui.focus_zone == FocusZone::Content
            && self.slot_actions_locked(self.media.ticks())
        {
            let label = self.tr("切換槽位中", "Changing slot");
            self.footer_text(label, 742 - self.footer_width(label), QUIET_INK);
        } else if !self.status.is_empty() {
            let right = if slots {
                742
            } else if page == Page::Gallery || links || endings {
                675
            } else {
                912
            };
            let label = self.ellipsize(
                &self.status,
                (right - x).max(16),
                FOOTER_FONT.0,
                FOOTER_FONT.1,
            );
            self.footer_text(&label, right - self.footer_width(&label), (109, 63, 24));
        } else if !center.is_empty() {
            // Protect the left control cluster in both languages at the common size.
            let label =
                self.ellipsize(&center, (480 - x).max(12) * 2, FOOTER_FONT.0, FOOTER_FONT.1);
            self.footer_text(&label, 480 - self.footer_width(&label) / 2, ink);
        }
    }
    fn footer_width(&self, label: &str) -> i32 {
        self.media.width(label, FOOTER_FONT.0, FOOTER_FONT.1)
    }
    fn footer_text(&self, label: &str, x: i32, ink: (i32, i32, i32)) {
        self.media
            .baseline_text(label, (x, FOOTER_BASELINE), FOOTER_FONT, ink);
    }
    fn footer_action(&self, bounds: Rect, label: &str, focused: bool, direction: Option<bool>) {
        if focused {
            let highlight = Rect {
                y: bounds.y + 5,
                h: 35,
                ..bounds
            };
            self.moon_footer_focus(highlight);
        }
        let w = self.footer_width(label);
        let mut x = bounds.x + (bounds.w - w - if direction.is_some() { 13 } else { 0 }) / 2;
        let ink = if focused { INK } else { QUIET_INK };
        if let Some(next) = direction {
            // Draw the chevron separately: U+2039/U+203A are absent from Jinling
            // and otherwise force the whole caption onto a different face.
            let arrow_x = if next { x + w + 7 } else { x };
            for row in -4_i32..=4 {
                let dx = if next { 4 - row.abs() } else { row.abs() };
                self.media.rect(
                    arrow_x + dx,
                    FOOTER_ICON_Y + 12 + row,
                    2,
                    1,
                    (ink.0, ink.1, ink.2, 255),
                );
            }
            if !next {
                x += 13;
            }
        }
        self.footer_text(label, x, ink);
    }
    pub fn render(&self) -> Result<(), String> {
        let cold = match self.ui.page {
            Page::Save => 1,
            Page::Load => 2,
            Page::Chart => 4,
            Page::Gallery => 8,
            Page::Music => 16,
            Page::Settings => 32,
            Page::Viewer => 64,
            _ => 0,
        };
        let seen = self.seen_busy_pages.get();
        if cold & !seen != 0 {
            self.present_busy(self.tr("切換中…", "Switching…"))?;
        }
        self.seen_busy_pages.set(seen | cold);
        self.render_at(self.media.ticks())
    }
    /// Observe the existing App render once, then submit/replay only owned paint.
    /// Transitional reference capture, not a second App or a new layout engine.
    #[cfg(all(feature = "native-assets", feature = "media"))]
    pub fn native_paint_at(&self, now: u32) -> Result<crate::native_assets::PaintTape, String> {
        self.media.capture_paint(|| self.render_at(now))
    }
    #[doc(hidden)]
    pub fn render_at(&self, now: u32) -> Result<(), String> {
        if self.ui.page != Page::Reading {
            self.reading_motion.borrow_mut().reset();
        }
        let sheet = match self.ui.page {
            Page::Gallery => self.ui.focus / GALLERY_PAGE_SIZE,
            Page::Save | Page::Load => self.ui.slot_page,
            _ => 0,
        };
        let route = crate::ui_motion::Route::new(self.ui.page, self.ui.tab, sheet);
        let frame = self
            .ui_motion
            .borrow_mut()
            .sample(route, now, self.preferences.motion);
        let captured = self
            .media
            .ui_begin(frame.changed, self.ui.page == Page::Confirm);
        if !captured {
            self.media.clear((6, 22, 76));
        }
        let result = self.render_content(now);
        if captured {
            self.media.ui_end_styled(frame, None);
        }
        result.and_then(|()| self.media.check_error())
    }
    pub(super) fn present_busy(&self, message: &str) -> Result<(), String> {
        // Reuse the last composited frame; never reload a scene, read back GPU
        // pixels, animate in a blocking loop, or allocate another render target.
        let captured = self.media.ui_begin(true, true);
        if !captured {
            self.media.clear((16, 38, 68));
        }
        let notice = crate::localized_ui::power_notice(self.ui_language());
        let width = self.media.width(message, 22, 0);
        let notice_width = self.media.width(notice, 16, 0);
        let w = (width.max(notice_width) + 60).max(248);
        let card = Rect {
            x: (960 - w) / 2,
            y: (544 - 132) / 2,
            w,
            h: 132,
        };
        let surface = (227, 238, 252, 255);
        self.moon_round(
            Rect {
                y: card.y + 3,
                ..card
            },
            26,
            (4, 15, 38, 68),
        );
        self.moon_round(card, 26, surface);
        let moon = Rect {
            x: (960 - 22) / 2,
            y: card.y + 18,
            w: 22,
            h: 22,
        };
        self.moon_round(moon, 11, (44, 83, 133, 255));
        self.moon_round(
            Rect {
                x: moon.x + 6,
                y: moon.y - 3,
                w: 19,
                h: 19,
            },
            10,
            surface,
        );
        self.moon_round(
            Rect {
                x: moon.x + 16,
                y: moon.y + 4,
                w: 4,
                h: 4,
            },
            2,
            (84, 136, 193, 255),
        );
        // Center the status itself, independently of the icon and translated warning.
        self.row_caption(message, (960 - width) / 2, card, 22, INK);
        self.row_caption(
            notice,
            (960 - notice_width) / 2,
            Rect {
                y: card.y + 87,
                h: 24,
                ..card
            },
            16,
            QUIET_INK,
        );
        if captured {
            self.media.ui_end_styled(
                crate::ui_motion::Frame {
                    changed: true,
                    alpha: 255,
                    offset: 0,
                    style: crate::ui_motion::Style::Dissolve,
                },
                None,
            );
            self.ui_motion.borrow_mut().after_busy();
        }
        self.media.present();
        self.media.check_error()
    }
    fn viewer_image(&self) -> Option<String> {
        let name = self.viewer_name()?;
        Some(self.path(&format!(
            "images/{}/{name}.png",
            if name.starts_with("cmo_") { "bg" } else { "cg" }
        )))
    }
    // Draw soft corners with a few short SDL strips, without requiring textures or shaders.
    pub(super) fn focus_panel(&self, r: Rect, light_scene: bool) {
        let (fill, edge) = if light_scene {
            ((224, 240, 255, 209), (32, 74, 123, 240))
        } else {
            ((91, 150, 220, 62), (184, 226, 255, 244))
        };
        self.media.rect(r.x, r.y + 5, r.w, r.h - 10, fill);
        for (row, inset) in [5, 3, 2, 1, 1].into_iter().enumerate() {
            let row = row as i32;
            self.media
                .rect(r.x + inset, r.y + row, r.w - 2 * inset, 1, fill);
            self.media
                .rect(r.x + inset, r.y + r.h - 1 - row, r.w - 2 * inset, 1, fill);
        }
        self.focus_outline(r, edge);
    }
    pub(super) fn focus_outline(&self, r: Rect, edge: (i32, i32, i32, i32)) {
        self.media.rect(r.x + 5, r.y, r.w - 10, 2, edge);
        self.media.rect(r.x + 5, r.y + r.h - 2, r.w - 10, 2, edge);
        self.media.rect(r.x, r.y + 5, 2, r.h - 10, edge);
        self.media.rect(r.x + r.w - 2, r.y + 5, 2, r.h - 10, edge);
        for (row, inset, width) in [(1, 3, 2), (2, 2, 3), (3, 1, 3), (4, 1, 2)] {
            for y in [r.y + row, r.y + r.h - 1 - row] {
                self.media.rect(r.x + inset, y, width, 1, edge);
                self.media
                    .rect(r.x + r.w - inset - width, y, width, 1, edge);
            }
        }
    }
    fn focus_indicator(&self, target: Rect, now: u32) -> Rect {
        self.ui_motion
            .borrow_mut()
            .focus(target, now, self.preferences.motion)
    }
    pub(super) fn render_content(&self, now: u32) -> Result<(), String> {
        *self.render_error.borrow_mut() = None;
        self.media.filter(None, (255, 255, 255));
        if self.ui.page != Page::Title {
            self.title_art.reset();
            self.media.stop_title_movie();
        }
        if self.ui.page != Page::Confirm {
            self.media.clear((6, 22, 76));
        }
        if self.ui.page == Page::Reading {
            self.render_reading(now)?;
        } else if self.ui.page == Page::Viewer {
            if let Some(asset) = self.viewer_image() {
                if let Err(error) = self.media.image(&asset, 0, 0, 960, 544, 255, 1) {
                    *self.render_error.borrow_mut() = Some(error);
                }
            }
            if let Some(viewer) = self.viewer.as_ref().filter(|v| v.hud_visible) {
                let scene = &self.gallery.category(viewer.category).scenes[viewer.scene];
                let (s, ns, v, nv) = self
                    .gallery
                    .viewer_stats(viewer, |name| self.gallery_unlocked(name));
                self.media.rect(0, 448, 960, 96, (6, 22, 76, 225));
                let caption = format!(
                    "{}    {} {s}/{ns}    {} {v}/{nv}",
                    scene.label_with(|zh, en| self.tr(zh, en).to_owned()),
                    self.tr("場景", "Scene"),
                    self.tr("差分", "Var")
                );
                self.media
                    .text(&self.ellipsize(&caption, 712, 20, 0), 28, 454, 20, 0, WHITE);
                self.media.text(
                    self.tr(
                        "左右：看圖   上下：差分   L/R：場景   確認/H：隱藏欄",
                        "Left/right: image   Up/down: variant   L/R: scene   Confirm/H: HUD",
                    ),
                    28,
                    480,
                    16,
                    0,
                    SILVER,
                );
                for i in 0..nv {
                    let r = viewer_variant_rect(i);
                    self.media.text(
                        &format!("{}", i + 1),
                        r.x + 14,
                        r.y + 10,
                        18,
                        0,
                        if i + 1 == v { WHITE } else { SILVER },
                    );
                    self.media.line(
                        r.x + 6,
                        r.y + r.h - 4,
                        r.w - 12,
                        if i + 1 == v {
                            (239, 245, 255, 240)
                        } else {
                            (186, 209, 235, 80)
                        },
                    );
                }
                for (i, label) in [
                    self.tr("上一張", "Prev image"),
                    self.tr("下一張", "Next image"),
                    self.tr("上一場景", "Prev scene"),
                    self.tr("下一場景", "Next scene"),
                    self.tr("關閉", "Close"),
                ]
                .iter()
                .enumerate()
                {
                    let r = viewer_button_rect(i);
                    self.media
                        .line(r.x + 12, r.y, r.w - 24, (186, 209, 235, 100));
                    let width = self.media.width(label, 18, 0);
                    self.media
                        .text(label, r.x + (r.w - width) / 2, r.y + 12, 18, 0, SILVER);
                }
            }
        } else {
            if self.ui.page == Page::Pause && self.ui.reading_context() {
                self.render_stage(&self.vm.state.stage, self.phase_badge_alpha())?;
                self.media.rect(0, 0, 960, 544, (11, 24, 49, 158));
            } else if !matches!(self.ui.page, Page::Title | Page::Confirm) {
                self.media
                    .image(crate::sky::backdrop(self.ui.page), 0, 0, 960, 544, 255, 0)?;
            }
            if self.ui.page == Page::Title {
                self.render_title_art()?;
                let ink = (22, 45, 79);
                for (i, label) in self.title_labels().iter().enumerate() {
                    let r = title_rect(i);
                    let size = if self.preferences.english { 19 } else { 22 };
                    let face = TITLE_SCREEN_FACE;
                    let width = self.media.width(label, size, face);
                    let x = r.x + (r.w - width) / 2;
                    if i == self.ui.focus {
                        self.media.title_highlight(label, x, r.y + 5, size, face);
                    } else {
                        self.media.text(label, x, r.y + 5, size, face, ink);
                    }
                }
                let extras = format!(
                    "{}  ·  L / R  ·  {}/9",
                    self.tr("附加鑑賞", "Extras"),
                    self.vm.cleared_count()
                );
                let width = self.media.width(&extras, 14, TITLE_SCREEN_FACE);
                self.media
                    .text(&extras, (960 - width) / 2, 495, 14, TITLE_SCREEN_FACE, ink);
            } else if matches!(self.ui.page, Page::Save | Page::Load) {
                self.render_slots(now);
            } else if self.ui.page == Page::Gallery {
                self.render_gallery();
            } else if self.ui.page == Page::Affection {
                self.render_affection();
            } else if self.ui.page == Page::Data {
                self.render_data();
            } else if self.ui.page == Page::Confirm {
                self.render_confirmation();
            } else if self.ui.page == Page::Settings {
                self.render_fusion_settings(now);
            } else if self.ui.page == Page::About {
                self.interior_header(self.tr("關於本作", "About"));
                self.render_about(104);
            } else if self.ui.page == Page::Music {
                self.render_music();
            } else if matches!(self.ui.page, Page::Chart | Page::ChartDetail) {
                self.render_chart();
            } else {
                self.render_moonlit_menu(now);
            }
            if !matches!(self.ui.page, Page::Title | Page::Confirm) {
                self.footer();
            }
        }
        if !self.status.is_empty()
            && matches!(self.ui.page, Page::Reading | Page::Title | Page::Viewer)
        {
            let face = if self.ui.page == Page::Title {
                TITLE_SCREEN_FACE
            } else {
                0
            };
            let note = self.ellipsize(&self.status, 540, 14, face);
            let width = self.media.width(&note, 14, face);
            self.media
                .rect(922 - width - 18, 18, width + 18, 28, (8, 22, 54, 220));
            self.media
                .text(&note, 922 - width - 9, 23, 14, face, (242, 220, 170));
        }
        if let Some(e) = self.render_error.borrow_mut().take() {
            return Err(e);
        }
        self.media.check_error()
    }
    fn render_slots(&self, now: u32) {
        self.interior_header(self.tr(
            if self.ui.page == Page::Save {
                "保存進度"
            } else {
                "讀取存檔"
            },
            if self.ui.page == Page::Save {
                "Save"
            } else {
                "Load"
            },
        ));
        for i in 0..4 {
            self.moon_panel(save_rect(i), 12);
        }
        if self.ui.focus_zone == FocusZone::Content && self.ui.focus < QUICK_SLOT_FOCUS {
            let ornament = self.focus_indicator(save_rect(self.ui.focus.min(3)), now);
            self.moon_card_focus(ornament);
        }
        for i in 0..4 {
            let r = save_rect(i);
            let id = self.ui.slot_page * 4 + i + 1;
            let card = self.slot_card(id);
            let thumb = self.slot_thumb(id);
            if matches!(card, SlotCard::Ready { .. }) && thumb.is_file() {
                let _ = self.media.image(
                    &thumb.to_string_lossy(),
                    r.x + 10,
                    r.y + 12,
                    144,
                    90,
                    255,
                    1,
                );
            } else {
                self.media
                    .rect(r.x + 10, r.y + 12, 144, 90, (12, 36, 80, 32));
                self.media
                    .line(r.x + 24, r.y + 57, 116, (186, 209, 235, 50));
                self.media.text("—", r.x + 74, r.y + 35, 20, 0, SILVER);
            }
            self.media
                .text(&format!("{id:03}"), r.x + 170, r.y + 18, 17, 0, SILVER);
            if let SlotCard::Ready { chapter, timestamp } = card {
                self.draw_wrapped(&chapter, r.x + 170, r.y + 48, 153, 20, 0, WHITE, 2);
                self.media.text(
                    &format!("UTC {timestamp}"),
                    r.x + 12,
                    r.y + 119,
                    16,
                    0,
                    SILVER,
                );
            } else {
                self.media.text(
                    if card == SlotCard::Unreadable {
                        self.tr("無法讀取", "Unreadable")
                    } else {
                        self.tr("空存檔位", "Empty slot")
                    },
                    r.x + 170,
                    r.y + 62,
                    19,
                    0,
                    SILVER,
                );
            }
        }
    }
    pub(super) fn row_caption(
        &self,
        label: &str,
        x: i32,
        r: Rect,
        size: i32,
        ink: (i32, i32, i32),
    ) {
        let baseline = r.y + r.h / 2 + self.media.text_midline(label, size, 0);
        self.media
            .baseline_text(label, (x, baseline), (size, 0), ink);
    }

    pub(super) fn interior_header(&self, title: &str) {
        let r = INTERIOR_BACK;
        let arrow = if self.ui.focus_zone == FocusZone::Back {
            self.moon_round(
                Rect {
                    x: r.x - 3,
                    y: r.y - 3,
                    w: r.w + 6,
                    h: r.h + 6,
                },
                25,
                (137, 222, 255, 255),
            );
            self.moon_round(r, 22, (229, 241, 255, 255));
            (22, 43, 70, 255)
        } else {
            self.moon_panel(r, 22);
            (239, 245, 255, 255)
        };
        let (x, y) = (r.x + 18, r.y + 22);
        for step in 0..7 {
            self.media.rect(x + step, y - step, 2, 2, arrow);
            self.media.rect(x + step, y + step, 2, 2, arrow);
        }
        self.row_caption(title, 90, r, 27, WHITE);
    }

    fn render_moonlit_menu(&self, now: u32) {
        let page = self.ui.page;
        let header = match page {
            Page::Pause => self.tr("物語選單", "Story menu"),
            Page::Extras => self.tr("附加鑑賞", "Extras"),
            Page::History => self.tr("文本履歷", "Reading history"),
            Page::Help => self.tr("操作說明", "Controls"),
            _ => return,
        };
        self.interior_header(header);
        let pause = page == Page::Pause;
        let sheet = page != Page::Help;
        let labels = self.labels();
        let history = page == Page::History;
        let count = if history {
            self.history_rows.len()
        } else {
            labels.len()
        };
        let start = self.ui.focus.saturating_add(1).saturating_sub(9);
        let first = menu_row_rect(page, 0);
        let rows = count.saturating_sub(start).min(9);
        let last = menu_row_rect(page, rows.saturating_sub(1));
        self.moon_panel(
            Rect {
                x: first.x - 10,
                y: first.y - 8,
                w: first.w + 20,
                h: last.y + last.h - first.y + 16,
            },
            14,
        );
        if pause {
            self.render_pause_context();
        }
        if count == 0 {
            self.row_caption(
                self.tr("尚無閱讀記錄", "No reading history yet"),
                first.x + 14,
                first,
                19,
                SILVER,
            );
            return;
        }
        let content_focus = sheet && self.ui.focus_zone == FocusZone::Content;
        if content_focus {
            let focus = menu_row_rect(page, self.ui.focus - start);
            self.moon_round(self.focus_indicator(focus, now), 9, (58, 100, 146, 255));
        }
        let label_at = |i: usize| {
            if history {
                self.history_rows[i].1.as_str()
            } else {
                labels[i].as_str()
            }
        };
        for (i, label) in (start..start + rows).map(|i| (i, label_at(i))) {
            let r = menu_row_rect(page, i - start);
            let inset = 14;
            if i + 1 < start + rows
                && (!content_focus || (i != self.ui.focus && i + 1 != self.ui.focus))
            {
                self.media
                    .line(r.x + inset, r.y + r.h, r.w - 2 * inset, (143, 177, 219, 45));
            }
            if sheet {
                let ink = if content_focus && i == self.ui.focus {
                    WHITE
                } else {
                    SILVER
                };
                let size = if pause || page == Page::Extras {
                    23
                } else {
                    20
                };
                if history {
                    self.row_caption(label, r.x + inset, r, size, ink);
                } else {
                    let short = self.ellipsize(label, r.w - 2 * inset, size, 0);
                    self.row_caption(&short, r.x + inset, r, size, ink);
                }
            } else {
                let lines =
                    text::wrap(label, r.w - 2 * inset, |line| self.media.width(line, 17, 0));
                let height = 19;
                let count = lines.len().min(2);
                for (j, line) in lines.iter().take(count).enumerate() {
                    let line_bounds = Rect {
                        y: r.y + (r.h - height * count as i32) / 2 + j as i32 * height,
                        h: height,
                        ..r
                    };
                    self.row_caption(line, r.x + inset, line_bounds, 17, SILVER);
                }
            }
        }
    }

    fn render_pause_context(&self) {
        let r = Rect {
            x: 548,
            y: 96,
            w: 378,
            h: 278,
        };
        self.moon_panel(r, 16);
        let x = r.x + 24;
        self.media
            .text(self.tr("當前物語", "CURRENT STORY"), x, 121, 16, 0, SILVER);
        let chapter = self.vm.get("save_name").text();
        let label = if chapter.is_empty() {
            self.tr("閱讀已暫停", "Reading paused")
        } else {
            &chapter
        };
        self.draw_wrapped(label, x, 155, r.w - 48, 26, 0, WHITE, 2);
        self.media.line(x, 228, r.w - 48, (143, 177, 219, 64));
        let detail = self.tr(
            "從原處繼續閱讀，或在這裏管理進度與閱讀設定。",
            "Resume where you left off, or manage your progress and reading settings here.",
        );
        self.draw_wrapped(detail, x, 246, r.w - 48, 18, 0, SILVER, 4);
    }

    fn render_confirmation(&self) {
        let panel = CONFIRM_PANEL;
        self.moon_round(panel, 25, (19, 41, 68, 255));
        let (title, detail, action) = self.confirmation_copy();
        let lines = text::wrap(title, panel.w - 48, |line| self.media.width(line, 25, 0));
        let top = if lines.len() > 1 { 184 } else { 196 };
        for (i, line) in lines.iter().take(3).enumerate() {
            let r = Rect {
                y: top + i as i32 * 31,
                h: 31,
                ..panel
            };
            let w = self.media.width(line, 25, 0);
            self.row_caption(line, r.x + (r.w - w) / 2, r, 25, WHITE);
        }
        if lines.len() < 3 {
            let r = Rect {
                y: 246,
                h: 32,
                ..panel
            };
            let w = self.media.width(detail, 16, 0);
            self.row_caption(detail, r.x + (r.w - w) / 2, r, 16, SILVER);
        }
        let buttons = [action, self.tr("返回", "Back")];
        for i in 0..buttons.len() {
            self.moon_round(confirm_rect(i), 12, (25, 52, 79, 255));
        }
        let target = confirm_rect(self.ui.focus);
        self.moon_round(target, 12, (221, 234, 255, 255));
        for (i, label) in buttons.into_iter().enumerate() {
            let r = confirm_rect(i);
            let label = self.ellipsize(label, r.w - 28, 20, 0);
            self.row_caption(
                &label,
                r.x + 14,
                r,
                20,
                if i == self.ui.focus { INK } else { WHITE },
            );
        }
    }

    fn render_about(&self, top: i32) {
        const SOURCE_URL: &str = "https://github.com/En-nagakiro/BlueGlassHD";
        self.moon_panel(
            Rect {
                x: 32,
                y: top,
                w: 896,
                h: 284,
            },
            16,
        );
        let x = 58;
        self.media.text(
            self.tr("專案來源", "PROJECT ORIGINS"),
            x,
            top + 24,
            17,
            0,
            SILVER,
        );
        self.media.text("BlueGlassHD", x, top + 54, 32, 0, WHITE);
        self.media
            .text(SOURCE_URL, x, top + 103, 18, 0, (174, 218, 255));
        self.media.line(x, top + 142, 844, (143, 177, 219, 70));
        self.draw_wrapped(
            self.tr(
                "本作基於 En-nagakiro 的 BlueGlassHD 二次開發，為經典《月姬》製作原生掌機移植。",
                "This native handheld port of the classic Tsukihime builds on En-nagakiro's BlueGlassHD.",
            ),
            x, top + 158, 844, 20, 0, WHITE, 2,
        );
        self.draw_wrapped(
            self.tr(
                "感謝 En-nagakiro 分享成果並付出的心力，也感謝所有參與及支持 BlueGlassHD 的朋友。",
                "Thank you to En-nagakiro for sharing the project and to everyone who contributed to or supported BlueGlassHD.",
            ),
            x, top + 218, 844, 18, 0, SILVER, 2,
        );
        self.media.text(
            self.tr(
                "原作：TYPE-MOON（2000） · 原生引擎：Rust / SDL2 · 非官方移植",
                "Original: TYPE-MOON (2000)  ·  Native engine: Rust / SDL2  ·  Unofficial port",
            ),
            x,
            top + 302,
            16,
            0,
            SILVER,
        );
        self.media.text(
            self.tr(
                "原作素材與自備字體僅供本地使用。",
                "Original game assets and user-provided fonts are for local use.",
            ),
            x,
            top + 325,
            15,
            0,
            SILVER,
        );
    }

    fn render_fusion_settings(&self, now: u32) {
        self.interior_header(self.tr("選項設置", "Settings"));
        let note = self.tr("閱讀，是最重要的事。", "Make it comfortable to read.");
        self.row_caption(
            note,
            924 - self.media.width(note, 16, 0),
            INTERIOR_BACK,
            16,
            SILVER,
        );
        let tabs: [&str; SETTINGS_TAB_COUNT] = [
            self.tr("畫面", "Display"),
            self.tr("閱讀", "Reading"),
            self.tr("聲音", "Audio"),
            self.tr("操作", "Controls"),
            self.tr("字體", "Fonts"),
            self.tr("關於", "About"),
        ];
        self.moon_round(SETTINGS_TAB_BAR, 24, (25, 52, 79, 255));
        for (i, label) in tabs.into_iter().enumerate() {
            let r = settings_tab_rect(i);
            let selected = self.ui.tab == i;
            if selected {
                self.moon_round(
                    Rect {
                        x: r.x + 2,
                        w: r.w - 4,
                        ..r
                    },
                    20,
                    (221, 234, 255, 255),
                );
            }
            if selected && self.ui.focus_zone == FocusZone::Tabs {
                self.focus_outline(r, (137, 222, 255, 255));
            }
            let w = self.media.width(label, 16, 0);
            self.row_caption(
                label,
                r.x + (r.w - w) / 2,
                r,
                16,
                if selected { INK } else { SILVER },
            );
        }
        if self.ui.tab == SETTINGS_ABOUT_TAB {
            self.render_about(settings_row_rect(0).y);
            return;
        }
        let labels = self.setting_labels();
        let first = settings_row_rect(0);
        self.moon_round(
            Rect {
                h: first.h * labels.len() as i32,
                ..first
            },
            16,
            (19, 41, 68, 255),
        );
        if self.ui.focus_zone == FocusZone::Content
            && self.ui.focus < labels.len()
            && !self.language_locked(self.ui.focus)
        {
            let r = settings_row_rect(self.ui.focus);
            let target = Rect {
                x: r.x + 6,
                y: r.y + 3,
                w: r.w - 12,
                h: r.h - 6,
            };
            let animated = self.focus_indicator(target, now);
            self.moon_round(animated, 10, (59, 100, 145, 235));
        }
        for (i, label) in labels.iter().enumerate() {
            let r = settings_row_rect(i);
            let (name, value) = label.split_once("   ").unwrap_or((label, ""));
            if self.language_locked(i) {
                self.render_locked_language(r, name, value);
                continue;
            }
            let stepper = self.ui.tab == 4 && matches!(i, 0 | 2 | 3);
            let slider = self.ui.tab == 2 && i < 3;
            let right = r.x + r.w - 17;
            let name_width = if value.is_empty() { r.w - 38 } else { 225 };
            self.row_caption(
                &self.ellipsize(name, name_width, 18, 0),
                r.x + 18,
                r,
                18,
                WHITE,
            );
            if slider {
                let zone = settings_slider_rect(i);
                let (left, span, y) = (zone.x + 9, zone.w - 18, r.y + r.h / 2);
                let pos = left + self.preferences.volume[i] * span / 100;
                self.moon_round(
                    Rect {
                        x: left,
                        y: y - 3,
                        w: span,
                        h: 6,
                    },
                    3,
                    (77, 103, 135, 255),
                );
                self.moon_round(
                    Rect {
                        x: left,
                        y: y - 3,
                        w: pos - left,
                        h: 6,
                    },
                    3,
                    (211, 227, 252, 255),
                );
                self.moon_round(
                    Rect {
                        x: pos - 7,
                        y: y - 7,
                        w: 14,
                        h: 14,
                    },
                    7,
                    (231, 240, 255, 255),
                );
                self.row_caption(
                    value,
                    left - 9 - self.media.width(value, 13, 0),
                    r,
                    13,
                    SILVER,
                );
            } else if stepper {
                let w = self.media.width(value, 16, 0);
                self.moon_round(
                    Rect {
                        x: 305,
                        y: r.y + 6,
                        w: 162,
                        h: 34,
                    },
                    9,
                    (24, 51, 79, 255),
                );
                self.row_caption("-", 323, r, 18, WHITE);
                self.row_caption(value, 386 - w / 2, r, 16, WHITE);
                self.row_caption("+", 438, r, 18, WHITE);
            } else if let Some(on) = self.preferences.toggle_value(self.ui.tab, i) {
                let y = r.y + r.h / 2 - 11;
                self.moon_round(
                    Rect {
                        x: right - 41,
                        y,
                        w: 41,
                        h: 22,
                    },
                    11,
                    if on {
                        (96, 147, 204, 255)
                    } else {
                        (57, 80, 111, 255)
                    },
                );
                self.moon_round(
                    Rect {
                        x: right - if on { 19 } else { 38 },
                        y: y + 3,
                        w: 16,
                        h: 16,
                    },
                    8,
                    (239, 245, 255, 255),
                );
            } else if !value.is_empty() {
                let value = self.ellipsize(value, 176, 16, 0);
                self.row_caption(
                    &value,
                    right - self.media.width(&value, 16, 0),
                    r,
                    16,
                    SILVER,
                );
            }
            if i + 1 < labels.len() {
                self.media
                    .line(r.x + 18, r.y + r.h - 1, r.w - 36, (152, 185, 220, 43));
            }
        }
        self.render_settings_preview(now);
    }

    fn render_locked_language(&self, r: Rect, name: &str, value: &str) {
        // Show the restriction before interaction, including when the D-pad skips this row.
        let muted = (161, 172, 186);
        let hint = (181, 193, 206);
        let bg = (37, 52, 70, 255);
        self.moon_round(
            Rect {
                x: r.x + 6,
                y: r.y + 1,
                w: r.w - 12,
                h: r.h - 2,
            },
            9,
            bg,
        );
        let (x, y) = (r.x + 18, r.y + 14);
        let steel = (159, 173, 191, 255);
        self.moon_round(
            Rect {
                x: x + 2,
                y,
                w: 10,
                h: 13,
            },
            5,
            steel,
        );
        self.moon_round(
            Rect {
                x: x + 4,
                y: y + 2,
                w: 6,
                h: 10,
            },
            3,
            bg,
        );
        self.moon_round(
            Rect {
                x,
                y: y + 7,
                w: 14,
                h: 11,
            },
            3,
            steel,
        );
        self.media.rect(x + 6, y + 10, 2, 5, bg);
        let vx = r.x + r.w - 17 - self.media.width(value, 16, 0);
        self.row_caption(value, vx, r, 16, muted);
        let available = vx - x - 34;
        for (line, offset, size, ink) in
            [(name, 3, 16, muted), (self.language_hint(), 23, 14, hint)]
        {
            let line = self.ellipsize(line, available, size, 0);
            self.row_caption(
                &line,
                x + 25,
                Rect {
                    y: r.y + offset,
                    h: 20,
                    ..r
                },
                size,
                ink,
            );
        }
    }

    fn render_settings_preview(&self, now: u32) {
        let r = Rect {
            x: 508,
            y: 154,
            w: 420,
            h: 286,
        };
        self.moon_round(r, 16, (10, 25, 44, 255));
        self.media
            .line(r.x + 24, 393, r.w - 48, (111, 148, 191, 85));
        self.media.text(
            self.tr("閱讀效果 · LIVE PREVIEW", "READING · LIVE PREVIEW"),
            532,
            184,
            14,
            0,
            SILVER,
        );
        let p = &self.preferences;
        let face = [0, 2, 3, 4, 5][p.font.min(4)];
        let pitch = p.font_size + p.line_gap;
        let sample = [
            self.tr("月光從窗沿落下來。", "Moonlight fell through the window."),
            self.tr("那些未曾說出口的話，", "Some words were never said."),
            self.tr("彷彿都藏在夜色裏。", "The night kept them."),
        ];
        let key = (
            self.story_language(),
            p.english,
            p.font_size,
            face,
            p.tracking,
            pitch,
        );
        let mut layout = self.preview_layout.borrow_mut();
        if layout.as_ref().is_none_or(|last| last.key != key) {
            let capacity = (1 + 133 / pitch.max(1)) as usize;
            let rows = preview_rows(sample, capacity, |ch| {
                self.media.story_width(ch, p.font_size, face) + p.tracking
            });
            *layout = Some(PreviewLayout { key, rows });
        }
        let rows = &layout.as_ref().unwrap().rows;
        let first = 301 - (rows.len() as i32 - 1) * pitch / 2;
        for (i, (line, paragraph)) in rows.iter().enumerate() {
            let mut x = 532;
            let baseline = first + i as i32 * pitch;
            for glyph in line.chars() {
                let advance = self.media.story_width(glyph, p.font_size, face);
                if x + advance > 902 {
                    break;
                }
                self.media.story_glyph(
                    &glyph.to_string(),
                    (x, baseline),
                    (p.font_size, face),
                    WHITE,
                    i32::from(p.reading_contrast),
                    if *paragraph == 0 && p.reading_contrast {
                        128
                    } else {
                        255
                    },
                );
                x += advance + p.tracking;
            }
            if i + 1 == rows.len() && p.ctc {
                self.render_wait_cursor_at(
                    Rect {
                        x: (x + 5).min(902),
                        y: baseline - p.font_size / 2 - 6,
                        w: 18,
                        h: 20,
                    },
                    false,
                    now,
                );
            }
        }
        let info = self.media.font_info(face, "月");
        let family = if info.loaded {
            info.family.as_str()
        } else {
            self.tr("字體缺失 · 使用回退", "Font missing · fallback")
        };
        self.media
            .text(&self.ellipsize(family, 210, 15, 0), 532, 407, 15, 0, SILVER);
        let metrics = format!("{} px  ·  +{} px", p.font_size, p.line_gap);
        self.media.text(
            &metrics,
            904 - self.media.width(&metrics, 15, 0),
            407,
            15,
            0,
            SILVER,
        );
    }

    fn render_gallery(&self) {
        self.interior_header(self.tr("繪畫鑑賞", "Gallery"));
        let category = self.gallery.category(self.ui.tab);
        let stats = category.stats(|name| self.gallery_unlocked(name));
        let all = self
            .gallery
            .category(0)
            .stats(|name| self.gallery_unlocked(name));
        let start = self.ui.focus / GALLERY_PAGE_SIZE * GALLERY_PAGE_SIZE;
        let progress = format!(
            "{} {}/{} ({}%)    {} {}/{}",
            self.tr("本區", "Section"),
            stats.unlocked,
            stats.total,
            stats.percent(),
            self.tr("全部", "All"),
            all.unlocked,
            all.total
        );
        self.row_caption(
            &progress,
            918 - self.media.width(&progress, 17, 0),
            INTERIOR_BACK,
            17,
            SILVER,
        );
        self.moon_round(GALLERY_CATEGORY_BAR, 16, (25, 52, 79, 255));
        for (i, cat) in self.gallery.categories.iter().enumerate() {
            let r = gallery_category_rect(i);
            let label = self.tr(cat.chinese, cat.english);
            if i == self.ui.tab {
                self.moon_focus(Rect {
                    x: r.x + 3,
                    y: r.y + 2,
                    w: r.w - 6,
                    h: r.h - 5,
                });
            }
            if i == self.ui.tab && self.ui.focus_zone == FocusZone::Tabs {
                self.focus_outline(r, (137, 222, 255, 255));
            }
            let width = self.media.width(label, 18, 0);
            self.row_caption(
                label,
                r.x + (r.w - width) / 2,
                r,
                18,
                if i == self.ui.tab { INK } else { SILVER },
            );
        }
        for (j, scene) in category
            .scenes
            .iter()
            .skip(start)
            .take(GALLERY_PAGE_SIZE)
            .enumerate()
        {
            let r = gallery_rect(j);
            let art = Rect {
                x: r.x + 4,
                y: r.y + 4,
                w: r.w - 8,
                h: gallery_art_rect(j).h - 5,
            };
            let focused = self.ui.focus_zone == FocusZone::Content && start + j == self.ui.focus;
            if focused {
                self.moon_card_focus(r);
            } else {
                self.moon_panel(r, 10);
            }
            let unlocked: Vec<_> = scene
                .variants
                .iter()
                .filter(|name| self.gallery_unlocked(name))
                .collect();
            if let Some(name) = unlocked.first() {
                self.image(
                    &format!(
                        "images/{}/{}.png",
                        if name.starts_with("cmo_") { "bg" } else { "cg" },
                        name
                    ),
                    art.x,
                    art.y,
                    art.w,
                    art.h,
                    1,
                );
            } else {
                self.media
                    .rect(art.x, art.y, art.w, art.h, (10, 42, 102, 180));
                let label = self.tr("尚未解鎖", "Locked");
                let w = self.media.width(label, 20, 0);
                self.media.text(
                    label,
                    art.x + (art.w - w) / 2,
                    art.y + (art.h - 20) / 2,
                    20,
                    0,
                    SILVER,
                );
            }
            let label = format!(
                "{:02} {}",
                start + j + 1,
                scene.label_with(|zh, en| self.tr(zh, en).to_owned())
            );
            let count = format!("{}/{}", unlocked.len(), scene.variants.len());
            let caption = Rect {
                y: r.y + r.h - 28,
                h: 28,
                ..r
            };
            let count_x = r.x + r.w - 11 - self.media.width(&count, 15, 0);
            self.row_caption(
                &self.ellipsize(&label, count_x - r.x - 23, 17, 0),
                r.x + 11,
                caption,
                17,
                WHITE,
            );
            self.row_caption(
                &count,
                count_x,
                caption,
                15,
                if unlocked.len() == scene.variants.len() {
                    (242, 220, 170)
                } else {
                    SILVER
                },
            );
        }
    }
    pub(super) fn ellipsize(&self, text: &str, width: i32, size: i32, face: i32) -> String {
        if self.media.width(text, size, face) <= width {
            return text.into();
        }
        let mut s = String::new();
        for c in text.chars() {
            let mut next = s.clone();
            next.push(c);
            if self.media.width(&(next.clone() + "…"), size, face) > width {
                break;
            }
            s = next
        }
        s + "…"
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_wrapped(
        &self,
        s: &str,
        x: i32,
        y: i32,
        w: i32,
        size: i32,
        face: i32,
        color: (i32, i32, i32),
        limit: usize,
    ) {
        for (i, l) in text::wrap(s, w, |s| self.media.width(s, size, face))
            .iter()
            .take(limit)
            .enumerate()
        {
            self.media
                .text(l, x, y + i as i32 * (size + 7), size, face, color);
        }
    }
    fn render_reading(&self, now: u32) -> Result<(), String> {
        let veil = self.render_stage(&self.vm.state.stage, self.phase_badge_alpha())?;
        let visible = self
            .cursor
            .as_ref()
            .map(text::Cursor::visible)
            .unwrap_or(usize::MAX);
        let latest_start = self
            .reading_layout()?
            .lines
            .iter()
            .position(|line| line.reveal.is_some())
            .unwrap_or(0);
        let presentation = self.reading_motion.borrow_mut().sample(
            crate::reading_motion::Interaction {
                pc: self.reading_text_pc,
                paragraphs: self.vm.state.page.len(),
                page: self.read_page,
                latest_start,
            },
            now,
            self.preferences.motion && !self.skip && self.choices.is_empty(),
        );
        let NvlFrame { page, pages, tail } = self.render_nvl_presented(
            NvlPage {
                source: &self.vm.state.page,
                index: self.read_page,
            },
            visible,
            veil,
            presentation,
        )?;
        if !self.choices.is_empty() {
            self.media.rect(
                150,
                290,
                660,
                (self.choices.len() as i32 * 44 + 16).min(230),
                (6, 22, 76, 245),
            );
            for (i, choice) in self.choices.iter().enumerate() {
                let y = 300 + i as i32 * 44;
                if self.ui.focus == i {
                    self.focus_panel(
                        Rect {
                            x: 166,
                            y: y - 4,
                            w: 628,
                            h: 42,
                        },
                        false,
                    );
                }
                self.media.text(
                    &self.ellipsize(choice, 600, 24, 0),
                    174,
                    y,
                    24,
                    0,
                    if i == self.ui.focus { WHITE } else { SILVER },
                );
            }
        }
        if self.preferences.ctc
            && self.choices.is_empty()
            && self.vm.state.stage.phase.is_none()
            && !self.vm.state.page.is_empty()
        {
            let (ready, inline_wait) = if let Some(cursor) = self.cursor.as_ref() {
                let limit = self.reading_page_limit()?;
                (cursor.ready_at(limit), cursor.blocked_manually_at(limit))
            } else {
                (true, false)
            };
            if ready || inline_wait {
                let is_page = self
                    .program
                    .ops
                    .iter()
                    .skip(self.vm.state.pc)
                    .take(24)
                    .take_while(|i| {
                        !matches!(
                            i.op,
                            Op::Text { .. }
                                | Op::Choice { .. }
                                | Op::Call { .. }
                                | Op::Jump { .. }
                                | Op::Return
                        )
                    })
                    .any(|i| matches!(i.op, Op::ClearPage));
                let turning = !inline_wait && (page + 1 < pages || is_page);
                let (x, baseline) =
                    tail.unwrap_or((NVL_LEFT, NVL_TOP + self.preferences.font_size));
                self.render_reading_cursor(x, baseline, turning, now);
            }
        }
        Ok(())
    }
    fn render_reading_cursor(&self, pen: i32, baseline: i32, turning: bool, now: u32) {
        const WIDTH: i32 = 18;
        const HEIGHT: i32 = 20;
        // Stay inside the reading-safe 4:3 area. A completely filled line uses
        // the space just beneath its end instead of painting over punctuation.
        let right = 840 - WIDTH;
        let near = pen + 5;
        let (x, y) = if near > right {
            (right, baseline + 2)
        } else {
            (
                near,
                baseline - (self.preferences.font_size + HEIGHT) / 2 + 2,
            )
        };
        self.render_wait_cursor_at(
            Rect {
                x,
                y,
                w: WIDTH,
                h: HEIGHT,
            },
            turning,
            now,
        );
    }
    fn render_wait_cursor_at(&self, r: Rect, turning: bool, now: u32) {
        let frame = if self.preferences.motion {
            ((u64::from(now) * 30 / 1000 + 56) % 105) as i32
        } else if turning {
            50
        } else {
            56
        };
        if self.media.wait_cursor(r, frame, turning) {
            return;
        }
        // Engine-only packages use a tiny, non-asset fallback across the same footprint.
        let pulse = if self.preferences.motion {
            (now / 100 % 5) as i32
        } else {
            2
        };
        for row in 0_i32..5 {
            let alpha = 182 - (pulse - row).abs() * 26;
            let width = if turning { 13 - row } else { 13 };
            self.media
                .rect(r.x + 2, r.y + 3 + row * 3, width, 1, (175, 202, 213, alpha));
        }
    }
    fn render_nvl(&self, nvl: NvlPage<'_>, visible: usize, veil: i32) -> Result<NvlFrame, String> {
        self.render_nvl_presented(nvl, visible, veil, crate::reading_motion::Frame::settled())
    }
    fn render_nvl_presented(
        &self,
        nvl: NvlPage<'_>,
        visible: usize,
        veil: i32,
        presentation: crate::reading_motion::Frame,
    ) -> Result<NvlFrame, String> {
        if nvl.source.is_empty() {
            return Ok(NvlFrame {
                page: 0,
                pages: 1,
                tail: None,
            });
        }
        let layout = self.layout_nvl(nvl.source)?;
        let per = self.text_lines_per_page();
        let pages = layout.lines.len().div_ceil(per).max(1);
        let page = nvl.index.min(pages - 1);
        if veil > 0 {
            self.media.reading_veil(veil);
        }
        let mut tail = None;
        for (i, line) in layout.lines.iter().skip(page * per).take(per).enumerate() {
            let mut x = NVL_LEFT;
            let active = line.reveal.is_some();
            let baseline = NVL_TOP
                + layout.size
                + i as i32 * layout.pitch
                + if active {
                    presentation.active_offset
                } else {
                    0
                };
            let effects = self.preferences.reading_contrast;
            let row = page * per + i;
            let fading_previous = presentation
                .previous_rows
                .is_some_and(|(from, to)| (from..to).contains(&row));
            let alpha = if active {
                presentation.active_alpha
            } else if effects && fading_previous {
                presentation.previous_alpha
            } else if effects {
                128
            } else {
                255
            };
            let alpha = alpha * presentation.page_alpha / 255;
            let outline = if effects { 1 } else { 0 };
            for span in line.clipped(visible).spans {
                let color = span.color.as_deref().and_then(hex_color).unwrap_or(WHITE);
                for glyph in span.text.chars() {
                    let advance = layout.glyph_widths[&glyph];
                    if !glyph.is_whitespace() {
                        let mut utf8 = [0; 4];
                        self.media.story_glyph(
                            glyph.encode_utf8(&mut utf8),
                            (x, baseline),
                            (layout.size, layout.face),
                            color,
                            outline,
                            alpha,
                        );
                        tail = Some((x + advance, baseline));
                    }
                    x += advance + layout.tracking;
                }
            }
        }
        Ok(NvlFrame { page, pages, tail })
    }

    pub(crate) fn text_lines_per_page(&self) -> usize {
        ((488 - NVL_TOP - self.preferences.font_size) / self.reading_pitch() + 1).max(1) as usize
    }
    fn reading_pitch(&self) -> i32 {
        self.preferences.font_size + self.preferences.line_gap
    }
    pub(super) fn open_history(&mut self) -> Result<(), String> {
        // Layout newest first and stop as soon as seven display rows are available.
        // Keep only a row caption and its owning rollback snapshot index, not a
        // second transcript; the original save/rollback state is untouched.
        const ROWS: usize = 7;
        let size = self.preferences.font_size;
        let face = [0, 2, 3, 4, 5][self.preferences.font];
        let tracking = self.preferences.tracking;
        let limit = if let Some(cursor) = &self.cursor {
            cursor.visible().min(self.reading_page_limit()?)
        } else {
            usize::MAX
        };
        let mut widths = std::collections::HashMap::new();
        let mut rows = Vec::with_capacity(ROWS);
        for (index, state) in self.vm.history.iter().enumerate().rev() {
            let Some(raw) = state.page.last() else {
                continue;
            };
            // A choice can snapshot the preceding paragraph again. Associate its
            // single preview with the newer state so restoring it reopens choices.
            if self
                .vm
                .history
                .get(index + 1)
                .is_some_and(|next| next.pending_choice.is_some() && next.page == state.page)
            {
                continue;
            }
            let current = state.pc == self.vm.state.pc && state.page == self.vm.state.page;
            let visible = if current { limit } else { usize::MAX };
            let plain = text::plain(raw)?;
            for ch in plain.chars().filter(|ch| *ch != '\n') {
                widths.entry(ch).or_insert_with(|| {
                    self.media
                        .story_width(if ch.is_control() { ' ' } else { ch }, size, face)
                });
            }
            let lines = text::layout(
                std::slice::from_ref(raw),
                NVL_WIDTH,
                self.reading_pitch(),
                visible,
                |s| text::tracked_width(s, tracking, |ch| widths[&ch]),
            )?;
            for line in lines.into_iter().rev() {
                let mut label = String::new();
                for span in line.spans {
                    label.extend(
                        span.text
                            .chars()
                            .map(|ch| if ch.is_control() { ' ' } else { ch }),
                    );
                }
                if !label.trim().is_empty() {
                    rows.push((index, label));
                    if rows.len() == ROWS {
                        break;
                    }
                }
            }
            if rows.len() == ROWS {
                break;
            }
        }
        self.media.check_error()?;
        rows.reverse();
        let width = menu_row_rect(Page::History, 0).w - 28;
        for (_, label) in &mut rows {
            *label = self.ellipsize(label, width, 20, 0);
        }
        self.media.check_error()?;
        self.history_rows = rows;
        self.ui.open(Page::History);
        Ok(())
    }

    fn reading_layout(&self) -> Result<std::cell::Ref<'_, ReadingLayout>, String> {
        self.layout_nvl(&self.vm.state.page)
    }
    fn layout_nvl(&self, source: &[String]) -> Result<std::cell::Ref<'_, ReadingLayout>, String> {
        let size = self.preferences.font_size;
        let face = [0, 2, 3, 4, 5][self.preferences.font];
        let tracking = self.preferences.tracking;
        let pitch = self.reading_pitch();
        let stale = self.reading_layout.borrow().as_ref().is_none_or(|old| {
            old.size != size
                || old.face != face
                || old.tracking != tracking
                || old.pitch != pitch
                || old.source != source
        });
        if stale {
            let mut widths = std::collections::HashMap::new();
            for raw in source {
                for glyph in text::plain(raw)?.chars().filter(|&ch| ch != '\n') {
                    widths
                        .entry(glyph)
                        .or_insert_with(|| self.media.story_width(glyph, size, face));
                }
            }
            let lines = text::layout(source, NVL_WIDTH, pitch, usize::MAX, |s| {
                text::tracked_width(s, tracking, |glyph| widths[&glyph])
            })?;
            *self.reading_layout.borrow_mut() = Some(ReadingLayout {
                source: source.to_vec(),
                size,
                face,
                tracking,
                pitch,
                lines,
                glyph_widths: widths,
            });
        }
        Ok(std::cell::Ref::map(
            self.reading_layout.borrow(),
            |layout| layout.as_ref().unwrap(),
        ))
    }
    pub(super) fn reading_page_count(&self) -> Result<usize, String> {
        Ok(self
            .reading_layout()?
            .lines
            .len()
            .div_ceil(self.text_lines_per_page())
            .max(1))
    }
    pub(super) fn first_latest_page(&self) -> Result<usize, String> {
        let reading = self.reading_layout()?;
        let line = reading
            .lines
            .iter()
            .position(|line| line.reveal.is_some())
            .unwrap_or(reading.lines.len().saturating_sub(1));
        Ok(line / self.text_lines_per_page())
    }
    pub(super) fn reading_page_limit(&self) -> Result<usize, String> {
        let reading = self.reading_layout()?;
        let per = self.text_lines_per_page();
        let pages = reading.lines.len().div_ceil(per).max(1);
        if self.read_page >= pages - 1 {
            return Ok(usize::MAX);
        }
        Ok(reading.lines[(self.read_page + 1) * per - 1]
            .reveal
            .map(|(_, end)| end)
            .unwrap_or(0))
    }
    pub(super) fn reading_next_screen(&mut self) -> Result<bool, String> {
        let last = self.reading_page_count()?.saturating_sub(1);
        self.read_page = self.read_page.min(last);
        if self.read_page == last {
            return Ok(false);
        }
        let limit = self.reading_page_limit()?;
        if self.cursor.as_ref().is_some_and(|c| !c.ready_at(limit)) {
            return Ok(false);
        }
        self.read_page += 1;
        self.next_at = self.media.ticks() + self.preferences.auto_delay as u32 * 1000;
        Ok(true)
    }
    /// Draw the stage and return the opacity of its reading grade.
    fn render_stage(&self, st: &Stage, badge_alpha: u8) -> Result<i32, String> {
        self.media.filter(
            st.monochrome.as_deref().and_then(hex_color),
            (255, 255, 255),
        );
        let luma = if st.kind == "solid" || st.name.is_empty() {
            let (r, g, b) = hex_color(&st.name).unwrap_or((0, 0, 0));
            self.media.clear((r, g, b));
            (54 * r + 183 * g + 19 * b + 128) / 256
        } else {
            let relative = format!("images/{}/{}.png", st.kind, st.name);
            let sample = |bounds, mode| {
                self.media
                    .stage_image(&self.path(&relative), bounds, mode)
                    .unwrap_or_else(|e| {
                        *self.render_error.borrow_mut() = Some(e);
                        0
                    })
            };
            if self.preferences.aspect == 2 {
                sample((0, 0, 960, 544), 2)
            } else {
                self.media.clear((0, 0, 0));
                if self.preferences.aspect == 0 {
                    self.image(&relative, 0, 0, 960, 544, 2);
                    self.media.rect(0, 0, 960, 544, (6, 22, 76, 170));
                }
                sample((120, 2, 720, 540), 1)
            }
        };
        if self.preferences.aspect != 2 {
            self.media.clip(true, 120, 2, 720, 540);
        }
        let ambient = if !self.preferences.ambient {
            (255, 255, 255)
        } else if st.name.ends_with('b') {
            (255, 242, 232)
        } else if st.name.ends_with('c') {
            (234, 240, 255)
        } else if st.name.ends_with(['d', 'e', 'f', 'g']) {
            (223, 232, 255)
        } else {
            (255, 255, 255)
        };
        self.media
            .filter(st.monochrome.as_deref().and_then(hex_color), ambient);
        for (slot, name) in &st.slots {
            let center = if self.preferences.aspect == 2 {
                match slot.as_str() {
                    "l" => 240,
                    "r" => 720,
                    _ => 480,
                }
            } else {
                match slot.as_str() {
                    "l" => 300,
                    "r" => 660,
                    _ => 480,
                }
            };
            let relative = format!("images/tachi/{name}.png");
            let (w, h) = self.media.image_size(&self.path(&relative))?;
            let width = (w as f64 * 540.0 / h as f64).round() as i32;
            self.image(&relative, center - width / 2, 2, width, 540, 0);
        }
        self.media.clip(false, 0, 0, 960, 544);
        self.media.filter(None, (255, 255, 255));
        if let Some(side) = &st.phase {
            for (key, badge) in [("phase_title_a", false), ("phase_title_b", true)] {
                let alpha = if badge { badge_alpha } else { 255 };
                if alpha == 0 {
                    continue;
                }
                let Some(path) = self.phase_artwork(key) else {
                    continue;
                };
                let (w, h) = self.media.image_size(&path)?;
                let height = (360.0 * h as f64 / w as f64).round() as i32;
                let x = if self.preferences.aspect == 2 {
                    if side == "left" {
                        40
                    } else {
                        560
                    }
                } else if side == "left" {
                    120
                } else {
                    480
                };
                let y = if badge {
                    if side == "left" {
                        54
                    } else {
                        497
                    }
                } else {
                    542 - height
                };
                self.media
                    .image(&path, x, y, 360, height.max(1), i32::from(alpha), 0)?;
            }
        }
        // Protect shadow detail; on the brightest artwork cap the grade at ~59%.
        let light = (luma - 52).clamp(0, 160);
        Ok((light * self.preferences.opacity.clamp(0, 100) * 150 + 8_000) / 16_000)
    }
    fn phase_artwork(&self, key: &str) -> Option<String> {
        let name = self.vm.get(key).text();
        if name.is_empty() || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
            return None;
        }
        let relative = format!("images/word/{name}.png");
        self.has_asset(&relative).then(|| self.path(&relative))
    }

    pub(super) fn phase_entry(
        &self,
        old: &Stage,
        current: &Stage,
        old_badge: u8,
        old_nvl: NvlPage<'_>,
    ) -> Result<(), String> {
        if !self.preferences.motion {
            return Ok(());
        }
        let mut background = current.clone();
        background.phase = None;
        self.stage_transition(
            old,
            &background,
            (old_badge, 0),
            (old_nvl, NvlPage::default()),
        )?;
        if self.phase_artwork("phase_title_a").is_some() {
            let mut title = current.clone();
            title.transition = if current.phase.as_deref() == Some("left") {
                "rcartain_fst"
            } else {
                "lcartain_fst"
            }
            .into();
            self.stage_transition(&background, &title, (0, 0), <NvlTransition>::default())?;
        }
        Ok(())
    }

    fn with_stage_targets(
        &self,
        old: &Stage,
        new: &Stage,
        badge: (u8, u8),
        nvl: NvlTransition<'_>,
        draw: impl FnOnce(i32, i32) -> Result<(), String>,
    ) -> Result<(), String> {
        *self.render_error.borrow_mut() = None;
        self.media.transition_begin()?;
        let result = (|| {
            let old_veil = self.render_stage(old, badge.0)?;
            self.render_nvl(nvl.0, usize::MAX, old_veil)?;
            self.media.transition_new();
            let new_veil = self.render_stage(new, badge.1)?;
            self.render_nvl(nvl.1, usize::MAX, new_veil)?;
            if let Some(error) = self.render_error.borrow_mut().take() {
                return Err(error);
            }
            draw(old_veil, new_veil)
        })();
        self.media.transition_end();
        result.and_then(|()| self.media.check_error())
    }

    fn draw_transition_frame(
        &self,
        name: &str,
        progress: f64,
        transition: crate::transition::Transition,
        mask: Option<&crate::transition::DirectionalMask>,
        full_master: (bool, bool),
    ) {
        if transition.kind == crate::transition::Kind::Scroll {
            let (offset, pillars) = crate::transition::scroll_frame(
                name,
                transition.seconds,
                self.preferences.aspect != 2,
                progress,
            );
            self.media
                .transition_scroll_frame(offset, pillars, full_master);
        } else if let Some(mask) = mask {
            let mut coverage = [0; 960];
            let pillars_alpha = mask.frame(progress, &mut coverage);
            self.media
                .transition_mask_frame(mask.horizontal, pillars_alpha, &coverage);
        } else if matches!(
            transition.kind,
            crate::transition::Kind::Shutter | crate::transition::Kind::Curtain
        ) {
            let mut coverage = [0; 960];
            let (horizontal, pillars) = crate::transition::sweep_frame(
                name,
                self.preferences.aspect != 2,
                progress,
                &mut coverage,
            );
            self.media
                .transition_mask_frame(horizontal, pillars, &coverage);
        } else {
            self.media.transition_frame(progress);
        }
    }

    fn transition_profile(
        &self,
        name: &str,
    ) -> Result<
        (
            crate::transition::Transition,
            Option<crate::transition::DirectionalMask>,
        ),
        String,
    > {
        let transition = crate::transition::Transition::parse(name)?;
        let mask = if self.preferences.classic_wipes {
            crate::transition::DirectionalMask::load(
                &self.data,
                name,
                transition,
                self.preferences.aspect != 2,
            )?
        } else {
            None
        };
        Ok((transition, mask))
    }

    #[cfg(feature = "test-input")]
    pub fn test_draw_transition_frame(&self, name: &str, progress: f64) -> Result<(), String> {
        let (transition, mask) = self.transition_profile(name)?;
        self.draw_transition_frame(name, progress, transition, mask.as_ref(), (false, false));
        Ok(())
    }

    pub(crate) fn stage_transition(
        &self,
        old: &Stage,
        new: &Stage,
        badge: (u8, u8),
        nvl: NvlTransition<'_>,
    ) -> Result<(), String> {
        if !self.preferences.motion {
            return Ok(());
        }
        let name = &new.transition;
        match name.as_str() {
            "flash_red" => return self.stage_flash(old, new, (255, 0, 0), 0.08, 0.28, nvl),
            "flash_white" => return self.stage_flash(old, new, (255, 255, 255), 0.08, 0.28, nvl),
            "flash_black" => return self.stage_flash(old, new, (0, 0, 0), 0.15, 0.35, nvl),
            "flash_blue" => return self.stage_flash(old, new, (0, 68, 255), 0.08, 0.25, nvl),
            _ => {}
        }
        let (transition, mask) = self.transition_profile(name)?;
        let covers_master = |s: &Stage| s.kind == "solid" || s.name.is_empty();
        let full_master = (covers_master(old), covers_master(new));
        use crate::transition::Kind;
        // 4:3 directional effects transition master/pillars only. The root
        // Pause (also used for nowaitdisp) draws the current NVL over them.
        let live_nvl = transition.kind == Kind::Cut
            || (self.preferences.aspect != 2
                && matches!(
                    transition.kind,
                    Kind::Scroll | Kind::Shutter | Kind::Curtain
                ));
        let targets = if live_nvl {
            <NvlTransition>::default()
        } else {
            nvl
        };
        self.with_stage_targets(old, new, badge, targets, |old_veil, new_veil| {
            let frames = (transition.seconds * 30.0) as i32;
            for i in 1..=frames {
                self.draw_transition_frame(
                    name,
                    i as f64 / frames as f64,
                    transition,
                    mask.as_ref(),
                    full_master,
                );
                if live_nvl {
                    let veil = old_veil + (new_veil - old_veil) * i / frames;
                    self.render_nvl(nvl.1, usize::MAX, veil)?;
                }
                self.media.present();
                self.media.delay(33);
            }
            Ok(())
        })
    }

    fn stage_flash(
        &self,
        old: &Stage,
        new: &Stage,
        color: (i32, i32, i32),
        fade_out: f64,
        fade_in: f64,
        nvl: NvlTransition<'_>,
    ) -> Result<(), String> {
        self.with_stage_targets(old, new, (255, 255), nvl, |_, _| {
            let frames = ((fade_out + fade_in) * 30.0).ceil() as i32;
            for i in 0..=frames {
                let seconds = i as f64 / frames as f64 * (fade_out + fade_in);
                let (scene, alpha) = if seconds < fade_out {
                    (0.0, seconds / fade_out)
                } else {
                    (
                        1.0,
                        ((fade_out + fade_in - seconds) / fade_in).clamp(0.0, 1.0),
                    )
                };
                self.media.transition_frame(scene);
                self.media.rect(
                    0,
                    0,
                    960,
                    544,
                    (color.0, color.1, color.2, (alpha * 255.0) as i32),
                );
                self.media.present();
                if i != frames {
                    self.media.delay(33);
                }
            }
            Ok(())
        })
    }

    fn stage_shake(
        &self,
        old: &Stage,
        new: &Stage,
        horizontal: bool,
        nvl: NvlTransition<'_>,
    ) -> Result<(), String> {
        self.with_stage_targets(old, new, (255, 255), nvl, |_, _| {
            for i in 0..12 {
                let offset = (if i % 2 == 0 { 1 } else { -1 }) * (6 - i / 2);
                self.media.shake(
                    if horizontal { offset } else { 0 },
                    if horizontal { 0 } else { offset },
                );
                self.media.present();
                self.media.delay(25);
            }
            Ok(())
        })
    }

    /// Returns whether the effect starts an interaction and publishes `new`.
    pub(crate) fn visual_effect(
        &self,
        name: &str,
        old: &Stage,
        new: &Stage,
        nvl: NvlTransition<'_>,
    ) -> Result<bool, String> {
        let (kind, arg) = name.split_once(':').unwrap_or((name, ""));
        if !self.preferences.motion {
            // The source pulse helper returns before calling with_statement.
            // Explicit effects still establish the new scene when animation is suppressed.
            return Ok(kind != "tsuki_cinematic_pulse");
        }
        match kind {
            "tsuki_flash" => self.stage_flash(
                old,
                new,
                hex_color(arg).unwrap_or((255, 255, 255)),
                0.06,
                0.22,
                nvl,
            )?,
            "tsuki_cinematic_pulse" if arg == "red" => {
                self.stage_flash(old, new, (255, 0, 0), 0.08, 0.28, nvl)?;
                self.stage_shake(new, new, false, (nvl.1, nvl.1))?;
            }
            "tsuki_cinematic_pulse" if arg == "white" => {
                self.stage_flash(old, new, (255, 255, 255), 0.08, 0.28, nvl)?
            }
            "tsuki_cinematic_pulse" => return Ok(false),
            "vpunch" | "hpunch" => self.stage_shake(old, new, kind == "hpunch", nvl)?,
            _ => return Err(format!("Unknown visual effect {name}")),
        }
        Ok(true)
    }
}

#[cfg(test)]
mod footer_typography_tests {
    use super::footer_navigation_label;

    #[test]
    fn footer_labels_do_not_send_arrow_glyphs_to_the_font_renderer() {
        for (pages, next, english, expected) in [
            (true, false, false, "上一頁"),
            (true, true, false, "下一頁"),
            (true, false, true, "Prev"),
            (true, true, true, "Next"),
            (false, false, false, "向上"),
            (false, true, false, "向下"),
            (false, false, true, "Up"),
            (false, true, true, "Down"),
        ] {
            assert_eq!(footer_navigation_label(pages, next, english), expected);
        }
    }
}

#[cfg(test)]
mod preview_tests {
    #[test]
    fn wrap_at_english_word_boundary_and_keep_cursor_row_when_space_is_tight() {
        let sample = [
            "Moonlight fell through the window.",
            "Some words were never said.",
            "The night kept them.",
        ];
        let rows = super::preview_rows(sample, 4, |c| if c == ' ' { 7 } else { 13 });
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0].0.trim(), "Moonlight fell through the");
        assert_eq!(rows[1].0, "window.");
        assert_eq!(rows[0].1, 0);
        assert_eq!(rows[1].1, 0);
        let large = super::preview_rows(sample, 3, |_| 18);
        assert_eq!(large.len(), 3);
        assert_eq!(large.last().unwrap().1, 2);
        assert!(large.last().unwrap().0.ends_with("them."));
    }
}
