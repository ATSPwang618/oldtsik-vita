use crate::{
    affection::{self, ENDINGS, HEROINES},
    app::{hex_color, App},
    render::{SILVER, WHITE},
    ui::*,
};
impl App {
    pub fn affection_live(&self) -> bool {
        self.ui.reading_context() && !self.vm.state.ended
    }
    pub fn affection_state(&self, index: usize) -> affection::ProfileState {
        affection::profile(&self.vm, index, self.affection_live())
    }
    pub(super) fn affection_labels(&self) -> Vec<String> {
        if self.ui.tab == 0 {
            HEROINES
                .iter()
                .map(|h| {
                    if self.preferences.english {
                        h.english
                    } else {
                        h.chinese
                    }
                    .into()
                })
                .collect()
        } else {
            let mut labels = ENDINGS
                .iter()
                .map(|e| {
                    format!(
                        "{} · {}",
                        if self.preferences.english {
                            HEROINES[e.heroine].english
                        } else {
                            HEROINES[e.heroine].chinese
                        },
                        if self.preferences.english {
                            e.english
                        } else {
                            e.chinese
                        }
                    )
                })
                .collect::<Vec<_>>();
            labels.push(self.tr("月蝕 · 隱藏終章", "Eclipse · Epilogue").into());
            labels
        }
    }
    pub(super) fn affection_activate(&mut self) {
        if self.ui.tab == 0 {
            let index = self.ui.focus.min(4);
            self.ui.tab = 1;
            self.ui.focus = HEROINES[index].endings[0];
            return;
        }
        let id = if self.ui.focus < ENDINGS.len() {
            ENDINGS[self.ui.focus].node
        } else {
            "ext_07"
        };
        if let Some(index) = self.chart.index(id) {
            self.chart_node = Some(index);
            self.ui.open(Page::ChartDetail);
            self.status.clear();
        }
    }
    pub fn affection_touch(&mut self, x: i32, y: i32) -> Result<(), String> {
        if self.ui.page != Page::Affection {
            return Ok(());
        }
        if (Rect {
            x: 42,
            y: 22,
            w: 360,
            h: 46,
        })
        .contains(x, y)
        {
            return self.input(Input::Back);
        }
        if let Some(tab) = (0..2).find(|i| affection_tab_rect(*i).contains(x, y)) {
            self.ui.tab = tab;
            self.ui.focus = 0;
            return Ok(());
        }
        if self.ui.tab == 0 {
            if let Some(index) = (0..5).find(|i| affection_hero_rect(*i).contains(x, y)) {
                self.ui.focus = index;
                return Ok(());
            }
            let hero = HEROINES[self.ui.focus.min(4)];
            if let Some(index) =
                (0..hero.endings.len()).find(|i| affection_ending_rect(*i).contains(x, y))
            {
                self.ui.tab = 1;
                self.ui.focus = hero.endings[index];
                self.affection_activate();
            }
        } else {
            let count = ENDINGS.len() + 1;
            let start = self.ui.focus.saturating_add(1).saturating_sub(6);
            if let Some(index) = (0..6)
                .find(|i| ending_row_rect(*i).contains(x, y))
                .map(|i| start + i)
                .filter(|i| *i < count)
            {
                self.ui.focus = index;
                self.affection_activate();
                return Ok(());
            }
            if ending_scroll_rect(false).contains(x, y) {
                return self.input(Input::Up);
            }
            if ending_scroll_rect(true).contains(x, y) {
                return self.input(Input::Down);
            }
        }
        Ok(())
    }
    pub(super) fn render_affection(&self) {
        self.interior_header(self.tr("人物與結局", "Heroines & endings"));
        let master = self.vm.get("persistent.unlock_all_routes").truth();
        let summary = format!(
            "{} {}/9{}",
            self.tr("已達成", "Cleared"),
            self.vm.cleared_count(),
            if master {
                self.tr("  ·  全部解鎖", "  ·  Master unlock")
            } else {
                ""
            }
        );
        self.row_caption(
            &summary,
            918 - self.media.width(&summary, 17, 0),
            INTERIOR_BACK,
            17,
            SILVER,
        );
        self.moon_round(
            Rect {
                x: 46,
                y: 76,
                w: 868,
                h: 38,
            },
            19,
            (25, 52, 79, 255),
        );
        for (i, label) in [
            self.tr("人物肖像", "Heroines"),
            self.tr("九結局與月蝕", "Endings / Eclipse"),
        ]
        .iter()
        .enumerate()
        {
            let r = affection_tab_rect(i);
            let selected = self.ui.tab == i;
            if selected {
                self.moon_round(
                    Rect {
                        x: r.x + 3,
                        y: r.y + 3,
                        w: r.w - 6,
                        h: r.h - 6,
                    },
                    16,
                    (221, 234, 255, 255),
                );
            }
            let w = self.media.width(label, 20, 0);
            self.row_caption(
                label,
                r.x + (r.w - w) / 2,
                r,
                20,
                if selected {
                    crate::fusion_style::INK
                } else {
                    SILVER
                },
            );
        }
        if self.ui.tab == 0 {
            self.render_heroine();
        } else {
            self.render_endings();
        }
    }
    fn render_heroine(&self) {
        let index = self.ui.focus.min(4);
        let hero = &HEROINES[index];
        let state = self.affection_state(index);
        let accent = hex_color(hero.color).unwrap_or(SILVER);
        self.moon_panel(
            Rect {
                x: 46,
                y: 124,
                w: 868,
                h: 48,
            },
            12,
        );
        self.moon_panel(
            Rect {
                x: 46,
                y: 177,
                w: 286,
                h: 315,
            },
            14,
        );
        self.moon_panel(
            Rect {
                x: 346,
                y: 177,
                w: 580,
                h: 315,
            },
            14,
        );
        for (i, h) in HEROINES.iter().enumerate() {
            let r = affection_hero_rect(i);
            if i == index {
                self.moon_focus(Rect {
                    x: r.x + 5,
                    w: r.w - 10,
                    ..r
                });
            }
            let label = if self.preferences.english {
                h.english
            } else {
                h.chinese
            };
            let w = self.media.width(label, 19, 0);
            self.row_caption(
                label,
                r.x + (r.w - w) / 2,
                r,
                19,
                if index == i {
                    crate::fusion_style::INK
                } else {
                    SILVER
                },
            );
        }
        let portrait = format!(
            "gui/portraits/{}_{}.png",
            hero.key,
            if state.warm { "warm" } else { "norm" }
        );
        if self.has_asset(&portrait) {
            self.image(&portrait, 68, 178, 242, 304, 1);
        } else {
            self.media.rect(68, 178, 242, 304, (10, 42, 102, 120));
            self.draw_wrapped(
                self.tr("未導入肖像", "No portrait imported"),
                88,
                300,
                202,
                20,
                0,
                SILVER,
                3,
            );
        }
        self.media.text(
            if self.preferences.english {
                hero.english
            } else {
                hero.chinese
            },
            360,
            183,
            30,
            0,
            WHITE,
        );
        self.media.text(
            self.tr(
                if index < 2 {
                    "表線 · 近月"
                } else {
                    "里線 · 遠月"
                },
                if index < 2 { "Near Side" } else { "Far Side" },
            ),
            360,
            222,
            18,
            0,
            SILVER,
        );
        let caption = if state.live {
            format!(
                "{}  {} / {}",
                self.tr("本周目好感", "Affection"),
                state.value,
                hero.maximum
            )
        } else {
            self.tr("尚未進入周目", "Start/load a game for live affection")
                .into()
        };
        self.media.text(&caption, 360, 252, 22, 0, accent);
        self.media.rect(360, 289, 548, 10, (186, 209, 235, 65));
        let fill = (548.0 * state.fraction).round_ties_even() as i32;
        if fill > 0 {
            self.media
                .rect(360, 289, fill, 10, (accent.0, accent.1, accent.2, 230));
        }
        for (i, ending) in hero.endings.iter().enumerate() {
            let e = ENDINGS[*ending];
            let done = state.endings[i];
            let r = affection_ending_rect(i);
            self.media
                .line(r.x, r.y + r.h - 3, r.w, (186, 209, 235, 130));
            let caption = format!(
                "{}  {}  ›",
                if done {
                    self.tr("已解鎖", "Unlocked")
                } else {
                    self.tr("未達成", "Locked")
                },
                if self.preferences.english {
                    e.english
                } else {
                    e.chinese
                }
            );
            self.media.text(
                &self.ellipsize(&caption, r.w - 16, 20, 0),
                r.x,
                r.y + 12,
                20,
                0,
                if done { accent } else { SILVER },
            );
        }
        self.media.text(
            self.tr(
                "確認查看此人物結局；結局項可開啟圖譜詳情",
                "Confirm: endings; select an ending for chart details",
            ),
            360,
            452,
            17,
            0,
            SILVER,
        );
        self.media.text(
            self.tr(
                "好感屬本周目；結局屬全局進度",
                "Affection is per run; endings are global",
            ),
            360,
            479,
            17,
            0,
            SILVER,
        );
    }
    fn render_endings(&self) {
        let labels = self.affection_labels();
        let start = self.ui.focus.saturating_add(1).saturating_sub(6);
        let master = self.vm.get("persistent.unlock_all_routes").truth();
        self.moon_panel(
            Rect {
                x: 36,
                y: 116,
                w: 888,
                h: 321,
            },
            14,
        );
        for (i, label) in labels.iter().enumerate().skip(start).take(6) {
            let r = ending_row_rect(i - start);
            let unlocked = if i < ENDINGS.len() {
                affection::visible(&self.vm, i)
            } else {
                self.vm.gate("is_tsukishoku_unlocked")
            };
            let focused = self.ui.focus == i;
            if focused {
                self.moon_focus(r);
            }
            let status = if i < ENDINGS.len() && affection::cleared(&self.vm, i) {
                self.tr("已達成", "Cleared")
            } else if i == ENDINGS.len() && self.vm.global.seen_labels.contains("eclipse") {
                self.tr("已閱覽", "Seen")
            } else if master {
                self.tr("全部解鎖", "Master")
            } else if unlocked {
                self.tr("可進入", "Unlocked")
            } else {
                self.tr("未達成", "Locked")
            };
            let ink = if focused {
                crate::fusion_style::INK
            } else if unlocked {
                WHITE
            } else {
                SILVER
            };
            let status_w = self.media.width(status, 16, 0);
            let right = r.x + r.w - 16;
            self.row_caption(
                &self.ellipsize(label, r.w - status_w - 44, 21, 0),
                r.x + 14,
                r,
                21,
                ink,
            );
            self.row_caption(
                status,
                right - status_w,
                r,
                16,
                if focused {
                    crate::fusion_style::QUIET_INK
                } else if unlocked {
                    (242, 220, 170)
                } else {
                    SILVER
                },
            );
        }
    }
}
