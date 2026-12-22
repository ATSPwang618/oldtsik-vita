use crate::{
    app::{App, ConfirmAction},
    ui::*,
};
impl App {
    pub(super) fn chart_cast(&self, index: usize) -> String {
        if self.story_language() != crate::localized_story::Language::Japanese {
            return self.chart.cast(index, self.preferences.english);
        }
        self.chart.nodes[index]
            .cast
            .split('、')
            .map(|name| self.tr(name.trim(), name.trim()))
            .collect::<Vec<_>>()
            .join("、")
    }

    pub(super) fn chart_fields(&self, index: usize) -> crate::chart::Fields<'_> {
        let zh = self.chart.fields(index, false);
        let en = self.chart.fields(index, true);
        crate::chart::Fields {
            day: self.tr(zh.day, en.day),
            title: self.tr(zh.title, en.title),
            desc: self.tr(zh.desc, en.desc),
            branch: self.tr(zh.branch, en.branch),
        }
    }

    pub(super) fn chart_indices(&self) -> Vec<usize> {
        self.chart.indices(self.ui.tab)
    }
    pub fn chart_selected(&self) -> Option<usize> {
        if self.ui.page == Page::ChartDetail {
            self.chart_node
        } else {
            self.chart_indices().get(self.ui.focus).copied()
        }
    }
    pub fn chart_select(&mut self, id: &str) -> bool {
        let Some(index) = self.chart.index(id) else {
            return false;
        };
        if !self.chart_indices().contains(&index) {
            self.ui.tab = 0;
        }
        if let Some(focus) = self.chart_indices().iter().position(|i| *i == index) {
            self.ui.focus_zone = FocusZone::Content;
            self.ui.focus = focus;
            true
        } else {
            false
        }
    }
    pub fn chart_locate(&mut self) -> bool {
        let Some(index) = self.chart.current(&self.vm) else {
            self.status = self.tr("尚無當前節點", "No current node").into();
            return false;
        };
        let id = self.chart.nodes[index].id.clone();
        if self.ui.page == Page::ChartDetail {
            self.ui.back();
        }
        if self.ui.page != Page::Chart {
            self.ui.reset(Page::Chart);
        }
        self.ui.tab = 0;
        self.status.clear();
        self.chart_select(&id)
    }
    pub(super) fn chart_follow(&mut self, outgoing: bool) {
        if let Some(index) = self.chart_selected() {
            let cards = self.chart_layout();
            if let Some((_, from)) = cards.iter().find(|(i, _)| *i == index) {
                let same_row = cards
                    .iter()
                    .filter(|(_, r)| {
                        r.y == from.y && if outgoing { r.x > from.x } else { r.x < from.x }
                    })
                    .min_by_key(|(_, r)| (r.x - from.x).abs());
                if let Some(&(i, _)) = same_row {
                    let id = self.chart.nodes[i].id.clone();
                    self.chart_select(&id);
                    return;
                }
            }
            let links = if outgoing {
                self.chart.outgoing(index)
            } else {
                self.chart.incoming(index)
            };
            if let Some(next) = links.first() {
                let id = self.chart.nodes[*next].id.clone();
                self.chart_select(&id);
            }
        }
    }
    pub(super) fn chart_links(&self) -> Vec<(bool, usize)> {
        let Some(index) = self.chart_node else {
            return Vec::new();
        };
        self.chart
            .incoming(index)
            .into_iter()
            .map(|i| (false, i))
            .chain(self.chart.outgoing(index).into_iter().map(|i| (true, i)))
            .collect()
    }
    pub(super) fn chart_detail_labels(&self) -> Vec<String> {
        let mut labels = vec![self.tr("從此節點開始", "Start from this node").into()];
        if self.ui.tab == 2 {
            labels.extend(self.chart_links().into_iter().map(|(outgoing, i)| {
                format!(
                    "{} {}",
                    if outgoing { "→" } else { "←" },
                    self.chart_fields(i).title
                )
            }));
        }
        labels
    }
    pub(super) fn chart_activate_detail(&mut self) -> Result<(), String> {
        let Some(index) = self.chart_node else {
            return Ok(());
        };
        if self.ui.tab == 2 && self.ui.focus > 0 {
            if let Some((_, next)) = self.chart_links().get(self.ui.focus - 1).copied() {
                let id = self.chart.nodes[next].id.clone();
                self.ui.back();
                self.chart_select(&id);
            }
            return Ok(());
        }
        if self.chart.unlocked(index, &self.program, &self.vm) {
            self.ask(
                ConfirmAction::Chart(index),
                self.tr(
                    "跳轉將取代當前進度，繼續？",
                    "Jump replaces current progress. Continue?",
                )
                .into(),
            );
        } else {
            self.status = self
                .tr("此節點尚未解鎖或資料缺失", "Node locked or unavailable")
                .into();
        }
        Ok(())
    }
    pub fn chart_touch(&mut self, x: i32, y: i32) -> Result<(), String> {
        if !matches!(self.ui.page, Page::Chart | Page::ChartDetail) {
            return Ok(());
        }
        if INTERIOR_BACK.contains(x, y) {
            return self.input(Input::Back);
        }
        self.ui.focus_zone = FocusZone::Content;
        if self.ui.page == Page::ChartDetail {
            if let Some(tab) = (0..3).find(|i| chart_detail_tab_rect(*i).contains(x, y)) {
                self.ui.tab = tab;
                self.ui.focus = 0;
                return Ok(());
            }
            if self.ui.tab == 2 {
                let count = self.chart_detail_labels().len();
                let start = self.ui.focus.saturating_add(1).saturating_sub(6);
                if let Some(index) = (0..6)
                    .find(|i| chart_link_rect(*i).contains(x, y))
                    .map(|i| start + i)
                    .filter(|i| *i < count)
                {
                    self.ui.focus = index;
                    return self.chart_activate_detail();
                }
                // Scroll controls remain reachable by touch even for Eclipse's nine incoming links.
                if gallery_page_rect(false).contains(x, y) {
                    return self.input(Input::Up);
                }
                if gallery_page_rect(true).contains(x, y) {
                    return self.input(Input::Down);
                }
            } else if chart_jump_rect().contains(x, y) {
                return self.chart_activate_detail();
            }
            return Ok(());
        }
        use crate::chart_canvas::{self as cv, DETAILS, JUMP, PREVIEW, VIEW};
        if let Some((_, &filter)) = cv::visible_filters(self.ui.tab)
            .iter()
            .enumerate()
            .find(|&(slot, &filter)| cv::tab_rect(slot, filter).contains(x, y))
        {
            self.ui.tab = filter;
            self.ui.focus = 0;
            return Ok(());
        }
        if (785..880).contains(&x) && (22..59).contains(&y) {
            self.chart_locate();
            return Ok(());
        }
        if PREVIEW.contains(x, y) || DETAILS.contains(x, y) {
            return self.input(Input::Confirm);
        }
        if JUMP.contains(x, y) {
            if let Some(i) = self.chart_selected() {
                if self.chart.unlocked(i, &self.program, &self.vm) {
                    self.ask(
                        ConfirmAction::Chart(i),
                        self.tr(
                            "跳轉將取代當前進度，繼續？",
                            "Jump replaces current progress. Continue?",
                        )
                        .into(),
                    );
                } else {
                    self.status = self.tr("此節點尚未解鎖", "Node locked").into();
                }
            }
            return Ok(());
        }
        let cards = self.chart_layout();
        let (scroll, max) = self.chart_scroll(&cards);
        if VIEW.contains(x, y) {
            if let Some(&(i, _)) = cards.iter().find(|(_, r)| r.contains(x, y + scroll)) {
                let id = self.chart.nodes[i].id.clone();
                self.chart_select(&id);
            }
        } else if (629..642).contains(&x) && (103..488).contains(&y) {
            let target = 103 + (y - 103) * max / 385 + 124;
            if let Some(&(i, _)) = cards.iter().min_by_key(|(_, r)| (target - r.y).abs()) {
                let id = self.chart.nodes[i].id.clone();
                self.chart_select(&id);
            }
        }
        Ok(())
    }
}
