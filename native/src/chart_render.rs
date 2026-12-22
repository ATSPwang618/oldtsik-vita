use crate::{
    app::App,
    chart::FILTERS,
    fusion_style::INK,
    render::{SILVER, WHITE},
    ui::*,
};
impl App {
    pub(super) fn render_chart(&self) {
        use crate::chart_canvas::{self as cv, DETAILS, JUMP, PREVIEW, VIEW};
        if self.ui.page == Page::ChartDetail {
            self.interior_header(self.tr("圖譜詳情", "Chart details"));
            self.render_chart_detail();
            return;
        }
        self.interior_header(self.tr("物語圖譜", "Flowchart"));
        self.moon_panel(cv::BOARD, 11);
        self.moon_panel(
            Rect {
                x: 654,
                y: 81,
                w: 286,
                h: 411,
            },
            11,
        );
        for (slot, &idx) in cv::visible_filters(self.ui.tab).iter().enumerate() {
            let r = cv::tab_rect(slot, idx);
            let f = &FILTERS[idx];
            let label = self.tr(f.chinese, f.english);
            let selected = self.ui.tab == idx;
            if selected {
                self.moon_focus(r);
                if self.ui.focus_zone == FocusZone::Tabs {
                    self.focus_outline(r, (137, 222, 255, 255));
                }
            }
            let label = self.ellipsize(label, r.w - 16, 16, 0);
            let x = r.x + (r.w - self.media.width(&label, 16, 0)) / 2;
            self.row_caption(&label, x, r, 16, if selected { INK } else { SILVER });
        }
        let total = self.chart.nodes.len();
        let unlocked: Vec<_> = (0..total)
            .map(|i| self.chart.unlocked(i, &self.program, &self.vm))
            .collect();
        let done = unlocked.iter().filter(|&&ok| ok).count();
        self.media.text(
            &format!(
                "{} {}/9   {} {done}/{total}",
                self.tr("結局", "Ends"),
                self.vm.cleared_count(),
                self.tr("節點", "Nodes")
            ),
            638,
            30,
            15,
            0,
            WHITE,
        );
        self.media.rect(638, 55, 256, 4, (175, 211, 248, 55));
        self.media.rect(
            638,
            55,
            (256 * done / total.max(1)) as i32,
            4,
            (182, 233, 255, 240),
        );
        let cards = self.chart_layout();
        let (scroll, max) = self.chart_scroll(&cards);
        let selected = self.chart_selected();
        let current = self.chart.current(&self.vm);
        self.row_caption(
            self.tr("章節 / 路線", "Chapter / route"),
            cv::HEADING.x,
            cv::HEADING,
            14,
            SILVER,
        );
        self.media.line(
            cv::HEADING.x,
            cv::HEADING.y + cv::HEADING.h + 2,
            cv::HEADING.w,
            (164, 202, 242, 40),
        );
        self.media
            .text(self.tr("定位當前", "Locate"), 802, 29, 14, 0, SILVER);
        if self.ui.tab == 0 {
            for (i, pair) in [
                ("愛爾奎特", "Arcueid"),
                ("希耶爾", "Ciel"),
                ("秋葉", "Akiha"),
                ("翡翠", "Hisui"),
                ("琥珀", "Kohaku"),
            ]
            .into_iter()
            .enumerate()
            {
                let name = self.tr(pair.0, pair.1);
                let x = cv::route_lane_center(i) - self.media.width(name, 13, 0) / 2;
                self.row_caption(name, x, cv::HEADING, 13, SILVER);
            }
        }
        self.media.clip(true, VIEW.x, VIEW.y, VIEW.w, VIEW.h);
        let separators: std::collections::BTreeSet<_> = cards
            .iter()
            .filter_map(|(_, r)| cv::row_separator_y(r.y).map(|y| y - scroll))
            .filter(|&y| (VIEW.y..VIEW.y + VIEW.h).contains(&y))
            .collect();
        for y in separators {
            self.media.line(VIEW.x, y, VIEW.w, (159, 201, 247, 18));
        }
        let on_screen = |r: Rect| r.y + r.h > VIEW.y && r.y < VIEW.y + VIEW.h;
        for edge in &self.chart.edges {
            let find = |id: &str| {
                self.chart
                    .index(id)
                    .and_then(|n| cards.iter().find(|c| c.0 == n))
                    .map(|c| c.1)
            };
            if let (Some(a), Some(b)) = (find(&edge.from), find(&edge.to)) {
                let ax = a.x + a.w / 2;
                let bx = b.x + b.w / 2;
                let ay = a.y + a.h / 2 - scroll;
                let by = b.y + b.h / 2 - scroll;
                if ay.max(by) < VIEW.y || ay.min(by) > VIEW.y + VIEW.h {
                    continue;
                }
                let tint = if selected == self.chart.index(&edge.from)
                    || selected == self.chart.index(&edge.to)
                {
                    (184, 220, 255, 206)
                } else {
                    (26, 75, 134, 222)
                };
                let mid = (ay + by) / 2;
                self.media
                    .rect(ax, ay.min(mid), 2, (ay - mid).abs() + 1, tint);
                self.media.line(ax.min(bx), mid, (ax - bx).abs(), tint);
                self.media
                    .rect(bx, by.min(mid), 2, (by - mid).abs() + 1, tint);
            }
        }
        let mut seen_rows = std::collections::BTreeSet::new();
        for &(i, mut r) in &cards {
            r.y -= scroll;
            if !on_screen(r) {
                continue;
            }
            let n = &self.chart.nodes[i];
            let fields = self.chart_fields(i);
            if seen_rows.insert(r.y) {
                self.chart_row_label(fields.day, r);
            }
            self.media.rect(r.x, r.y, r.w, r.h, (7, 32, 76, 185));
            if unlocked[i] {
                let path = n.thumb.replace(".webp", ".png");
                self.image(&path, r.x, r.y, r.w, r.h, 2);
                self.media
                    .rect(r.x, r.y + r.h - 19, r.w, 19, (5, 20, 53, 187));
                let label = crate::chart_reference::CAPTIONS
                    .iter()
                    .find(|p| p.0 == n.id)
                    .map_or(fields.title, |p| self.tr(p.1, p.2));
                self.media.text(
                    &self.ellipsize(label, r.w - 8, 13, 0),
                    r.x + 4,
                    r.y + r.h - 18,
                    13,
                    0,
                    WHITE,
                );
            } else {
                self.chart_center("? ? ?", Rect { y: r.y + 16, ..r }, 15, (139, 175, 220));
            }
            if (selected == Some(i) && self.ui.focus_zone == FocusZone::Content)
                || current == Some(i)
            {
                let edge = if current == Some(i) {
                    (244, 211, 156, 250)
                } else {
                    (184, 226, 255, 244)
                };
                self.focus_outline(r, edge);
            } else {
                self.media.line(r.x, r.y + r.h, r.w, (154, 195, 238, 98));
            }
        }
        self.media.clip(false, 0, 0, 960, 544);
        let track_x = VIEW.x + VIEW.w + 7;
        self.media
            .rect(track_x, VIEW.y, 3, VIEW.h, (144, 182, 230, 80));
        let bar = (VIEW.h * VIEW.h / (VIEW.h + max)).max(24);
        let top = VIEW.y
            + if max > 0 {
                (VIEW.h - bar) * scroll / max
            } else {
                0
            };
        self.media
            .rect(track_x - 1, top, 5, bar, (187, 220, 254, 221));
        let Some(index) = selected else { return };
        let node = &self.chart.nodes[index];
        let f = self.chart_fields(index);
        self.media
            .rect(PREVIEW.x, PREVIEW.y, PREVIEW.w, PREVIEW.h, (7, 32, 76, 167));
        if unlocked[index] {
            self.image(
                &node.thumb.replace(".webp", ".png"),
                PREVIEW.x,
                PREVIEW.y,
                PREVIEW.w,
                PREVIEW.h,
                2,
            );
        } else {
            self.chart_center(
                self.tr("未解鎖", "Locked"),
                Rect { y: 158, ..PREVIEW },
                21,
                SILVER,
            );
        }
        self.media.text(
            &self.ellipsize(
                if unlocked[index] {
                    self.tr(&node.sub, &node.sub)
                } else {
                    f.day
                },
                266,
                13,
                0,
            ),
            664,
            270,
            13,
            0,
            SILVER,
        );
        self.media.text(
            &self.ellipsize(if unlocked[index] { f.title } else { "? ? ?" }, 266, 19, 0),
            664,
            292,
            19,
            0,
            WHITE,
        );
        self.media.line(664, 321, 266, (156, 194, 235, 92));
        if unlocked[index] {
            self.draw_wrapped(f.desc, 664, 331, 266, 15, 0, SILVER, 3);
        } else {
            self.draw_wrapped(
                self.tr(
                    "推進物語以解鎖此節點。",
                    "Continue the story to unlock this node.",
                ),
                664,
                331,
                266,
                15,
                0,
                SILVER,
                3,
            );
        }
        self.moon_panel(DETAILS, 7);
        self.chart_center(self.tr("節點詳情", "Node details"), DETAILS, 17, WHITE);
        if unlocked[index] {
            self.moon_focus(JUMP);
        } else {
            self.moon_panel(JUMP, 7);
        }
        self.chart_center(
            self.tr("從此節點躍遷續玩", "Start from this node"),
            JUMP,
            16,
            if unlocked[index] { INK } else { SILVER },
        );
    }

    fn chart_row_label(&self, label: &str, card: Rect) {
        use crate::chart_canvas::{ROW_LABEL_WIDTH, VIEW};
        let r = Rect {
            x: VIEW.x,
            w: ROW_LABEL_WIDTH,
            ..card
        };
        let Some((date, chapter)) = label.split_once('·') else {
            self.row_caption(&self.ellipsize(label.trim(), r.w, 14, 0), r.x, r, 14, WHITE);
            return;
        };
        let center = r.y + r.h / 2;
        let date_row = Rect {
            y: center - 19,
            h: 18,
            ..r
        };
        let chapter_row = Rect {
            y: center + 1,
            h: 18,
            ..r
        };
        self.row_caption(
            &self.ellipsize(date.trim(), r.w, 13, 0),
            r.x,
            date_row,
            13,
            SILVER,
        );
        self.row_caption(
            &self.ellipsize(chapter.trim(), r.w, 14, 0),
            r.x,
            chapter_row,
            14,
            WHITE,
        );
    }

    fn chart_center(&self, label: &str, r: Rect, size: i32, color: (i32, i32, i32)) {
        let w = self.media.width(label, size, 0);
        self.media
            .text(label, r.x + (r.w - w) / 2, r.y + 4, size, 0, color);
    }
    fn render_chart_detail(&self) {
        let Some(index) = self.chart_node else {
            return;
        };
        let node = &self.chart.nodes[index];
        let fields = self.chart_fields(index);
        self.moon_panel(
            Rect {
                x: 34,
                y: 116,
                w: 892,
                h: 379,
            },
            12,
        );
        for (i, label) in [
            self.tr("物語梗概", "Story"),
            self.tr("分支與預設", "Branch / preset"),
            self.tr("關聯節點", "Connections"),
        ]
        .iter()
        .enumerate()
        {
            let r = chart_detail_tab_rect(i);
            let selected = self.ui.tab == i;
            if selected {
                self.moon_focus(Rect {
                    x: r.x + 4,
                    w: r.w - 8,
                    h: r.h - 2,
                    ..r
                });
                if self.ui.focus_zone == FocusZone::Tabs {
                    self.focus_outline(r, (137, 222, 255, 255));
                }
            }
            let w = self.media.width(label, 20, 0);
            self.row_caption(
                label,
                r.x + (r.w - w) / 2,
                r,
                20,
                if selected { INK } else { SILVER },
            );
        }
        let unlocked = self.chart.unlocked(index, &self.program, &self.vm);
        if self.ui.tab == 2 {
            let labels = self.chart_detail_labels();
            let start = self.ui.focus.saturating_add(1).saturating_sub(6);
            for (i, label) in labels.iter().enumerate().skip(start).take(6) {
                let r = chart_link_rect(i - start);
                let focused = self.ui.focus_zone == FocusZone::Content && i == self.ui.focus;
                if focused {
                    self.moon_focus(r);
                }
                self.row_caption(
                    &self.ellipsize(label, 820, 21, 0),
                    r.x + 14,
                    r,
                    21,
                    if focused { INK } else { SILVER },
                );
            }
            return;
        }
        if self.ui.tab == 0 {
            if unlocked {
                let path = node
                    .thumb
                    .strip_suffix(".webp")
                    .map(|s| format!("{s}.png"))
                    .unwrap_or_else(|| node.thumb.clone());
                self.image(&path, 46, 132, 240, 180, 1);
            } else {
                self.media.rect(46, 132, 240, 180, (10, 42, 102, 180));
                self.media
                    .text(self.tr("未解鎖", "Locked"), 110, 204, 22, 0, SILVER);
            }
            self.media.text(
                &self.ellipsize(fields.day, 588, 18, 0),
                320,
                120,
                18,
                0,
                SILVER,
            );
            self.draw_wrapped(fields.title, 320, 148, 588, 22, 0, WHITE, 2);
            self.draw_wrapped(fields.desc, 320, 210, 588, 20, 0, SILVER, 6);
            self.draw_wrapped(
                &format!("{}: {}", self.tr("登場", "Cast"), self.chart_cast(index)),
                46,
                374,
                868,
                18,
                0,
                SILVER,
                2,
            );
        } else {
            self.media.text(
                &self.ellipsize(fields.title, 868, 22, 0),
                46,
                126,
                22,
                0,
                WHITE,
            );
            self.draw_wrapped(fields.branch, 46, 166, 868, 20, 0, SILVER, 4);
            self.media.text(
                &format!(
                    "{}: {}  ·  {}",
                    self.tr("入口", "Target"),
                    node.branch_label,
                    if node.mode == "scene" {
                        self.tr("單獨觀看", "Scene replay")
                    } else {
                        self.tr("繼續物語", "Continue story")
                    }
                ),
                46,
                276,
                19,
                0,
                SILVER,
            );
            self.media.text(
                self.tr("起始變數（新進度）", "Initial variables (fresh run)"),
                46,
                310,
                19,
                0,
                SILVER,
            );
            if node.preset.is_empty() {
                self.media.text(
                    self.tr("使用預設初始值", "Use default state"),
                    46,
                    345,
                    20,
                    0,
                    SILVER,
                );
            }
            for (i, (key, value)) in node.preset.iter().enumerate() {
                self.media.text(
                    &format!("{key} = {}", value.text()),
                    46 + (i % 2) as i32 * 430,
                    345 + (i / 2) as i32 * 28,
                    20,
                    0,
                    SILVER,
                );
            }
        }
        let tag = format!(
            "{}  {}  {}",
            node.id,
            if self.chart.current(&self.vm) == Some(index) {
                self.tr("當前進度", "Current")
            } else if unlocked {
                self.tr("已解鎖", "Unlocked")
            } else if !self.chart.available(index, &self.program) {
                self.tr("資料缺失", "Unavailable")
            } else {
                self.tr("未解鎖", "Locked")
            },
            self.chart.badge(index)
        );
        self.media.text(&tag, 46, 419, 18, 0, SILVER);
        let r = chart_jump_rect();
        self.media.rect(
            r.x,
            r.y,
            r.w,
            r.h,
            (210, 231, 255, if unlocked { 30 } else { 10 }),
        );
        self.media.line(r.x, r.y + r.h, r.w, (186, 209, 235, 180));
        let label = if !unlocked {
            self.tr("尚不可跳轉", "Jump unavailable")
        } else if node.mode == "scene" {
            self.tr("觀看此場景（確認）", "Watch scene (Confirm)")
        } else {
            self.tr("從此節點續玩（確認）", "Continue from node (Confirm)")
        };
        let w = self.media.width(label, 22, 0);
        self.media.text(
            label,
            r.x + (r.w - w) / 2,
            r.y + 8,
            22,
            0,
            if unlocked { WHITE } else { SILVER },
        );
    }
}
