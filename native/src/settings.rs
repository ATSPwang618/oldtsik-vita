use crate::{
    app::{App, ConfirmAction},
    ui::{
        settings_row_rect, settings_slider_rect, settings_tab_rect, FocusZone, Input,
        SETTINGS_TAB_COUNT,
    },
};
impl crate::app::Preferences {
    // A translated caption (including the OFF state of a three-way selector)
    // does not determine which widget is drawn.
    pub(super) fn toggle_value(&self, tab: usize, row: usize) -> Option<bool> {
        Some(match (tab, row) {
            (0, 2) => self.ambient,
            (0, 3) => self.motion,
            (1, 2) => self.skip_unseen,
            (1, 3) => self.skip_choices,
            (1, 4) => self.ctc,
            (2, 3) => self.muted.iter().all(|m| *m),
            (2, 4) => self.muted[1],
            (2, 5) => self.muted[2],
            (4, 4) => self.reading_contrast,
            _ => return None,
        })
    }
}

impl App {
    pub(super) fn step_settings_tab(&mut self, d: i32) {
        self.ui.tab = (self.ui.tab as i32 + d).rem_euclid(SETTINGS_TAB_COUNT as i32) as usize;
        self.ui.focus = 0;
    }
    pub(super) fn language_locked(&self, row: usize) -> bool {
        self.ui.tab == 3 && row == 1 && self.ui.reading_context()
    }
    pub(super) fn language_hint(&self) -> &str {
        self.tr(
            "請返回標題後切換語言",
            "Change story language from the title menu",
        )
    }
    pub(super) fn settings_vertical(&mut self, input: Input) {
        let count = self.setting_labels().len();
        self.ui.input(input, count);
        if self.language_locked(self.ui.focus) {
            self.ui.input(input, count);
        }
    }
    pub(super) fn settings_touch(&mut self, x: i32, y: i32) -> Result<(), String> {
        if let Some(tab) = (0..SETTINGS_TAB_COUNT).find(|&i| settings_tab_rect(i).contains(x, y)) {
            if self.ui.tab != tab {
                self.ui.tab = tab;
                self.ui.focus = 0;
            }
            self.ui.focus_zone = FocusZone::Content;
            return Ok(());
        }
        if let Some(i) =
            (0..self.setting_labels().len()).find(|&i| settings_row_rect(i).contains(x, y))
        {
            if self.language_locked(i) {
                self.status = self.language_hint().into();
                return Ok(());
            }
            self.ui.focus = i;
            self.ui.focus_zone = FocusZone::Content;
            if self.ui.tab == 2 && i < 3 {
                let slider = settings_slider_rect(i);
                if slider.contains(x, y) {
                    // Match the track endpoints; the surrounding pixels are also tappable.
                    let dx = (x - slider.x - 9).clamp(0, slider.w - 18);
                    self.preferences.volume[i] = (dx * 100 + (slider.w - 18) / 2) / (slider.w - 18);
                    self.apply_preferences();
                    return self.persist();
                }
            }
            let stepper = self.ui.tab == 4 && matches!(i, 0 | 2 | 3);
            let delta = if stepper && (305..347).contains(&x) {
                -1
            } else {
                1
            };
            return self.setting_adjust(delta);
        }
        Ok(())
    }
    pub(super) fn setting_labels(&self) -> Vec<String> {
        let p = &self.preferences;
        let pair = |a: &str, b: &str| self.tr(a, b).to_owned();
        let yes = |v| {
            if v {
                self.tr("開啟", "ON")
            } else {
                self.tr("停用", "OFF")
            }
        };
        match self.ui.tab {
            0 => vec![
                format!(
                    "{}   {}",
                    pair("畫面比例", "Aspect"),
                    [
                        self.tr("4:3 完整畫面", "4:3 complete"),
                        self.tr("4:3 黑邊", "4:3 black"),
                        self.tr("16:9 裁切", "16:9 crop")
                    ][p.aspect]
                ),
                format!("{}   {}%", pair("文本底色", "Text veil"), p.opacity),
                format!("{}   {}", pair("環境調色", "Ambient tint"), yes(p.ambient)),
                format!(
                    "{}   {}",
                    pair("演出與界面動畫", "Story & UI motion"),
                    yes(p.motion)
                ),
                format!(
                    "{}   {}",
                    pair("劇情轉場", "Scene transitions"),
                    if p.classic_wipes {
                        self.tr("原版百葉／帘幕", "Classic shutters / curtains")
                    } else {
                        self.tr("柔邊掃景", "Soft sweep")
                    }
                ),
            ],
            1 => vec![
                format!("{}   {} cps", pair("文字速度", "Text speed"), p.cps),
                format!("{}   {} s", pair("自動等待", "Auto delay"), p.auto_delay),
                format!(
                    "{}   {}",
                    pair("跳過未讀", "Skip unread"),
                    yes(p.skip_unseen)
                ),
                format!(
                    "{}   {}",
                    pair("選項後快進", "Skip after choices"),
                    yes(p.skip_choices)
                ),
                format!("{}   {}", pair("等待提示", "Wait indicators"), yes(p.ctc)),
            ],
            2 => vec![
                format!("{}   {}%", pair("總音量", "Master volume"), p.volume[0]),
                format!("{}   {}%", pair("音樂音量", "Music volume"), p.volume[1]),
                format!("{}   {}%", pair("音效音量", "Effects volume"), p.volume[2]),
                format!(
                    "{}   {}",
                    pair("全部靜音", "Mute all"),
                    yes(p.muted.iter().all(|m| *m))
                ),
                format!("{}   {}", pair("音樂靜音", "Mute music"), yes(p.muted[1])),
                format!("{}   {}", pair("音效靜音", "Mute effects"), yes(p.muted[2])),
                pair("試聽音效", "Test sound effect"),
            ],
            3 => vec![
                format!(
                    "{}   {}",
                    pair("確認鍵", "Confirm button"),
                    if p.circle_confirm {
                        self.tr("圓圈 / X 鍵", "Circle / X key")
                    } else {
                        self.tr("叉號 / Z 鍵", "Cross / Z key")
                    }
                ),
                format!(
                    "{}   {}",
                    if self.locale_options() {
                        pair("界面與劇情語言", "Interface and story language")
                    } else {
                        pair("界面語言", "UI language")
                    },
                    if self.locale_options() {
                        self.story_language().label()
                    } else if p.english {
                        "English"
                    } else {
                        "中文"
                    }
                ),
                format!(
                    "{}   {}",
                    pair("側邊點擊回溯", "Touch rollback side"),
                    [
                        self.tr("停用", "OFF"),
                        self.tr("左側", "LEFT"),
                        self.tr("右側", "RIGHT")
                    ][p.touch_rollback]
                ),
                pair("恢復設定（需確認）", "Restore defaults (confirm)"),
            ],
            4 => vec![
                format!(
                    "{}   {} px",
                    pair("正文字號", "Story font size"),
                    p.font_size
                ),
                format!(
                    "{}   {}  ·  {}",
                    pair("正文字體", "Story font"),
                    [
                        "Noto Serif",
                        "LXGW WenKai",
                        "Noto Sans",
                        self.tr("方正金陵 Bold", "Jinling Bold"),
                        self.tr("方正細金陵 GBK", "Fine Jinling GBK")
                    ][p.font.min(4)],
                    if self.media.has_font([0, 2, 3, 4, 5][p.font.min(4)]) {
                        self.tr("已載入", "Loaded")
                    } else {
                        self.tr("缺失，使用回退字體", "MISSING / fallback")
                    }
                ),
                format!("{}   {} px", pair("字距", "Letter spacing"), p.tracking),
                format!(
                    "{}   {} px",
                    pair("額外行距", "Extra line spacing"),
                    p.line_gap
                ),
                format!(
                    "{}   {}",
                    pair("描邊與前文淡化", "Outline & earlier text dimming"),
                    yes(p.reading_contrast)
                ),
                pair(
                    "套用推薦字體：方正金陵 Bold",
                    "Apply recommended font: Jinling Bold",
                ),
            ],
            _ => Vec::new(),
        }
    }
    pub(super) fn notify_font_change(&self, next: usize) -> Result<(), String> {
        if self.preferences.font != next {
            self.present_busy(crate::localized_ui::font_notice(self.ui_language()))?;
        }
        Ok(())
    }
    pub(crate) fn setting_adjust(&mut self, delta: i32) -> Result<(), String> {
        let i = self.ui.focus;
        if self.language_locked(i) {
            self.status = self.language_hint().into();
            return Ok(());
        }
        match self.ui.tab {
            0 => match i {
                0 => {
                    self.preferences.aspect =
                        (self.preferences.aspect as i32 + delta).rem_euclid(3) as usize
                }
                1 => {
                    self.preferences.opacity = (self.preferences.opacity + delta * 5).clamp(20, 90)
                }
                2 => self.preferences.ambient = !self.preferences.ambient,
                3 => self.preferences.motion = !self.preferences.motion,
                4 => self.preferences.classic_wipes = !self.preferences.classic_wipes,
                _ => {}
            },
            1 => match i {
                0 => self.preferences.cps = (self.preferences.cps + delta * 5).clamp(0, 120),
                1 => {
                    self.preferences.auto_delay = (self.preferences.auto_delay + delta).clamp(1, 20)
                }
                2 => self.preferences.skip_unseen = !self.preferences.skip_unseen,
                3 => self.preferences.skip_choices = !self.preferences.skip_choices,
                4 => self.preferences.ctc = !self.preferences.ctc,
                _ => {}
            },
            2 => {
                if i < 3 {
                    self.preferences.volume[i] =
                        (self.preferences.volume[i] + delta * 5).clamp(0, 100)
                } else {
                    match i {
                        3 => {
                            let mute = !self.preferences.muted.iter().all(|m| *m);
                            self.preferences.muted = [mute; 3];
                        }
                        4 => self.preferences.muted[1] = !self.preferences.muted[1],
                        5 => self.preferences.muted[2] = !self.preferences.muted[2],
                        6 => match self.audio_path("ui_choice") {
                            Some(path) => {
                                if let Err(e) = self.media.effect(&path) {
                                    self.status = format!(
                                        "{}: {e}",
                                        self.tr("無法試聽音效", "Cannot test sound")
                                    );
                                } else {
                                    self.status.clear();
                                }
                            }
                            None => {
                                self.status = self
                                    .tr("缺少試聽音效 ui_choice", "Missing test sound ui_choice")
                                    .into()
                            }
                        },
                        _ => (),
                    }
                }
            }
            3 => match i {
                0 => self.preferences.circle_confirm = !self.preferences.circle_confirm,
                1 if self.locale_options() => return self.change_story_language(delta),
                1 => {
                    self.preferences.story_language = None;
                    self.preferences.english = !self.preferences.english;
                }
                2 => {
                    self.preferences.touch_rollback =
                        (self.preferences.touch_rollback as i32 + delta).rem_euclid(3) as usize
                }
                3 => self.ask(
                    ConfirmAction::ResetSettings,
                    self.tr("恢復全部設定？", "Restore all settings?").into(),
                ),
                _ => {}
            },
            4 => match i {
                0 => {
                    self.preferences.font_size =
                        (self.preferences.font_size + delta * 2).clamp(18, 34)
                }
                1 => {
                    let next = (self.preferences.font as i32 + delta).rem_euclid(5) as usize;
                    self.notify_font_change(next)?;
                    self.preferences.font = next;
                }
                2 => self.preferences.tracking = (self.preferences.tracking + delta).clamp(0, 5),
                3 => self.preferences.line_gap = (self.preferences.line_gap + delta).clamp(4, 24),
                4 => self.preferences.reading_contrast = !self.preferences.reading_contrast,
                5 => {
                    if self.media.has_font(4) {
                        self.notify_font_change(3)?;
                        self.preferences.font = 3;
                        self.status = self
                            .tr(
                                "已套用方正金陵 Bold，其他設定與存檔不變",
                                "Jinling Bold applied; other settings and saves unchanged",
                            )
                            .into();
                    } else {
                        self.status = self.tr("金陵字體未載入：請補齊資料包 fonts/jinling-bold.ttf", "Jinling is missing: supply fonts/jinling-bold.ttf in your data pack").into();
                    }
                }
                _ => {}
            },
            _ => return Ok(()),
        }
        self.apply_preferences();
        self.persist()
    }
}

#[cfg(test)]
mod tests {
    use crate::{app::Preferences, localized_story::Language};

    #[test]
    fn settings_switches_do_not_depend_on_translated_value_labels() {
        for language in [Language::Chinese, Language::Japanese, Language::English] {
            let prefs = Preferences {
                story_language: Some(language),
                english: language == Language::English,
                motion: false,
                skip_unseen: true,
                muted: [true, false, true],
                ..Preferences::default()
            };
            assert_eq!(prefs.toggle_value(0, 3), Some(false));
            assert_eq!(prefs.toggle_value(1, 2), Some(true));
            assert_eq!(prefs.toggle_value(2, 3), Some(false));
            assert_eq!(prefs.toggle_value(2, 5), Some(true));
            assert_eq!(prefs.toggle_value(3, 2), None); // three-way touch selector, not a switch
            assert_eq!(prefs.toggle_value(4, 4), Some(prefs.reading_contrast));
        }
    }
}
