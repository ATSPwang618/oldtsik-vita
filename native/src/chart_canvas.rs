use crate::{app::App, ui::Rect};

pub const BOARD: Rect = Rect {
    x: 22,
    y: 78,
    w: 618,
    h: 414,
};
pub const VIEW: Rect = Rect {
    x: 40,
    y: 116,
    w: 582,
    h: 362,
};
pub const ROW_LABEL_WIDTH: i32 = 102;
const LANES_X: i32 = VIEW.x + ROW_LABEL_WIDTH + 10;
const LANES_WIDTH: i32 = VIEW.x + VIEW.w - LANES_X;
pub const HEADING: Rect = Rect {
    x: VIEW.x,
    y: 87,
    w: VIEW.w,
    h: 23,
};

pub fn route_lane_center(slot: usize) -> i32 {
    let step = LANES_WIDTH / 5;
    LANES_X + slot as i32 * step + step / 2
}

pub const PREVIEW: Rect = Rect {
    x: 664,
    y: 92,
    w: 266,
    h: 166,
};
pub const DETAILS: Rect = Rect {
    x: 664,
    y: 407,
    w: 266,
    h: 35,
};
pub const JUMP: Rect = Rect {
    x: 664,
    y: 449,
    w: 266,
    h: 37,
};
const FIRST_ROW_Y: i32 = VIEW.y + 8;
const ROW_GAP: i32 = 16;

fn row_height(row: usize) -> i32 {
    match row {
        20 => 66,   // Eclipse
        21.. => 56, // Classroom
        _ => 54,
    }
}

pub fn row_separator_y(row_y: i32) -> Option<i32> {
    (row_y > FIRST_ROW_Y).then_some(row_y - ROW_GAP / 2)
}

pub const FILTER_ORDER: [usize; 10] = [0, 1, 2, 9, 3, 4, 5, 6, 7, 8];
pub fn visible_filters(selected: usize) -> &'static [usize] {
    if FILTER_ORDER[..4].contains(&selected) {
        &FILTER_ORDER[..4]
    } else {
        &FILTER_ORDER[4..]
    }
}

pub fn tab_rect(slot: usize, filter: usize) -> Rect {
    Rect {
        x: 215 + slot as i32 * 70,
        y: 29,
        // The final overview tab has a longer label than the route tabs.
        w: if filter == 9 { 120 } else { 68 },
        h: 30,
    }
}

impl App {
    pub fn chart_layout(&self) -> Vec<(usize, Rect)> {
        let filter = self.ui.tab;
        let indices = self.chart.indices(filter);
        let raw: Vec<_> = indices
            .iter()
            .filter_map(|&i| {
                let id = self.chart.nodes[i].id.as_str();
                if filter == 2 && id == "com_05" {
                    Some((i, 2, 3)) // Midnight Gate precedes the first Far Side row.
                } else if let Some(&(_, col, row)) =
                    super::chart_reference::POSITIONS.iter().find(|p| p.0 == id)
                {
                    Some((i, col, row))
                } else if id == "ext_07" {
                    Some((i, 2, 20))
                } else {
                    id.strip_prefix("ext_")
                        .and_then(|s| s.parse::<usize>().ok())
                        .filter(|n| (1..=6).contains(n))
                        .map(|n| (i, (n - 1) % 3, 21 + (n - 1) / 3))
                }
            })
            .collect();
        let mut rows: Vec<_> = raw.iter().map(|x| x.2).collect();
        rows.sort_unstable();
        rows.dedup();
        let tops: Vec<_> = rows
            .iter()
            .scan(FIRST_ROW_Y, |top, &row| {
                let y = *top;
                *top += row_height(row) + ROW_GAP;
                Some(y)
            })
            .collect();
        let mut columns: Vec<_> = raw.iter().filter(|x| x.2 < 20).map(|x| x.1).collect();
        columns.sort_unstable();
        columns.dedup();
        if filter == 0 {
            columns = (0..5).collect();
        }
        // Original lane/row order; remove empty lanes/rows in narrower views.
        let mut cards = Vec::with_capacity(raw.len());
        for (i, c, r) in raw {
            let (x, w) = if r == 20 {
                (260, 164)
            } else if r >= 21 {
                (LANES_X + 16 + c as i32 * 139, 104)
            } else {
                let col = columns.iter().position(|&x| x == c).unwrap_or(0) as i32;
                let count = columns.len().max(1) as i32;
                let step = LANES_WIDTH / count;
                let w = (step - 10).min(122);
                (LANES_X + col * step + (step - w) / 2, w)
            };
            let row = rows.binary_search(&r).unwrap();
            cards.push((
                i,
                Rect {
                    x,
                    y: tops[row],
                    w,
                    h: row_height(r),
                },
            ));
        }
        cards
    }
    pub fn chart_scroll(&self, cards: &[(usize, Rect)]) -> (i32, i32) {
        let max = (cards
            .iter()
            .map(|(_, r)| r.y + r.h + 8)
            .max()
            .unwrap_or(VIEW.y)
            - VIEW.y
            - VIEW.h)
            .max(0);
        let y = self
            .chart_selected()
            .and_then(|i| cards.iter().find(|c| c.0 == i))
            .map_or(VIEW.y, |c| c.1.y);
        ((y - VIEW.y - 124).clamp(0, max), max)
    }
    pub(super) fn chart_move_row(&mut self, down: bool) {
        let cards = self.chart_layout();
        if let Some(current) = self
            .chart_selected()
            .and_then(|i| cards.iter().find(|c| c.0 == i))
        {
            let target = cards
                .iter()
                .filter(|(_, r)| {
                    if down {
                        r.y > current.1.y
                    } else {
                        r.y < current.1.y
                    }
                })
                .min_by_key(|(_, r)| ((r.y - current.1.y).abs(), (r.x - current.1.x).abs()));
            if let Some(&(idx, _)) = target {
                let id = self.chart.nodes[idx].id.clone();
                self.chart_select(&id);
                return;
            }
        }
        if !down {
            self.ui.focus_zone = crate::ui::FocusZone::Tabs;
        }
    }
}
