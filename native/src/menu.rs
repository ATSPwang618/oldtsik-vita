use crate::{app::App, text, ui::Page};
impl App {
    pub(super) fn labels(&self) -> Vec<String> {
        let en = self.preferences.english;
        let pair = |zh: &str, enstr: &str| if en { enstr.to_owned() } else { zh.to_owned() };
        match self.ui.page {
            Page::Title => self.title_labels(),
            Page::Pause => vec![
                pair("返回物語", "Resume"),
                pair("保存進度", "Save"),
                pair("讀取存檔", "Load"),
                pair("文本履歷", "History"),
                pair("物語圖譜", "Flowchart"),
                pair("人物與結局", "Heroines / endings"),
                pair("選項設置", "Settings"),
                pair("返回標題", "Return to title"),
            ],
            Page::Extras => vec![
                pair("物語圖譜", "Flowchart"),
                pair("繪畫鑑賞", "Gallery"),
                pair("音樂鑑賞", "Music room"),
                pair("人物好感", "Affection"),
                pair("操作說明", "Controls"),
                pair("關於本作", "About"),
                pair("資源管理", "Data diagnostics"),
                pair("月蝕", "Eclipse"),
            ],
            Page::Settings => self.setting_labels(),
            Page::Save | Page::Load => (0..=crate::ui::QUICK_SLOT_FOCUS)
                .map(|i| if i == crate::ui::QUICK_SLOT_FOCUS {
                    pair("快捷存檔位", "Quick slot")
                } else { format!("{}", self.ui.slot_page * 4 + i + 1) })
                .collect(),
            Page::Chart => self
                .chart_indices()
                .iter()
                .map(|i| self.chart.fields(*i, en).title.to_owned())
                .collect(),
            Page::ChartDetail => self.chart_detail_labels(),
            Page::Gallery => self.filtered_gallery(),
            Page::Music => {
                let mut v = self
                    .tracks
                    .iter()
                    .enumerate()
                    .map(|(i, id)| {
                        let label = self.program.metadata["OST_TRACKS"]
                            .get(i)
                            .and_then(|r| r.get(if en { 2 } else { 1 }))
                            .and_then(|v| v.as_str())
                            .unwrap_or(id);
                        format!("{id}  {label}")
                    })
                    .collect::<Vec<_>>();
                v.extend([
                    pair("播放 / 暫停", "Play / pause"),
                    pair("上一曲", "Previous track"),
                    pair("下一曲", "Next track"),
                    pair("停止播放", "Stop"),
                    pair("播放位置", "Seek"),
                    pair("音量", "Volume"),
                ]);
                v
            }
            Page::History => self
                .vm
                .history
                .iter()
                .map(|s| {
                    s.page
                        .last()
                        .and_then(|t| text::plain(t).ok())
                        .unwrap_or_default()
                })
                .collect(),
            Page::Affection => self.affection_labels(),
            Page::Confirm => vec![pair("確認", "Confirm"), pair("取消", "Cancel")],
            Page::Help => vec![
                pair(
                    "方向鍵：選擇；確認 / 返回：可在設定互換",
                    "D-pad: select; confirm/back can be swapped",
                ),
                pair("Start / Tab：遊戲內選單", "Start / Tab: game menu"),
                pair("L / R，Q / E：分類 / 分頁", "L / R, Q / E: category / page"),
                pair(
                    "Square / A：自動；S：快進；Triangle / H：歷史",
                    "Square / A: auto; S: skip; Triangle / H: history",
                ),
                pair(
                    "存檔頁：確認保存；歷史鍵刪除本機存檔",
                    "Save/load: confirm; History key deletes native slot",
                ),
                pair(
                    "人物頁：方向鍵選人，L/R 結局總覽，確認查看圖譜",
                    "Heroines: directions select, L/R endings, confirm chart details",
                ),
                pair(
                    "圖譜：左側路線縮圖與進度，方向鍵選節點，確認詳情，L/R 篩選，H 定位",
                    "Chart: route thumbnails and progress left, directions select nodes, confirm details, L/R filter, H locate",
                ),
                pair(
                    "畫廊：左右看圖，上下差分，L/R 場景，確認隱藏欄",
                    "Gallery: left/right image, up/down variant, L/R scene, confirm HUD",
                ),
                pair(
                    "閱讀：可在設置啟用左右屏幕邊緣觸控回溯；前觸屏 / 滑鼠點擊選項或推進",
                    "Reading: enable left/right edge touch rollback in Settings; front touch / mouse selects or advances",
                ),
            ],
            _ => Vec::new(),
        }
    }
    pub(super) fn filtered_gallery(&self) -> Vec<String> {
        self.gallery
            .category(self.ui.tab)
            .scenes
            .iter()
            .map(|scene| scene.label(self.preferences.english))
            .collect()
    }
}
