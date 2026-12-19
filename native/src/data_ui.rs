use crate::{
    app::App,
    assets::{Audit, Problem},
    render::{SILVER, WHITE},
    ui::{Input, Rect, DATA_VERIFY},
};

#[derive(Default)]
pub(super) enum DataCheck {
    #[default]
    Idle,
    Running(Audit),
    Done(Audit),
    Cancelled,
    Error(String),
}
const ROWS: usize = 5;
impl App {
    pub(super) fn data_input(&mut self, input: Input) -> bool {
        match input {
            Input::Confirm if matches!(self.data_check, DataCheck::Running(_)) => true,
            Input::Confirm => {
                self.ui.focus = 0;
                self.status.clear();
                self.data_check = match if self.data.packed() {
                    Audit::with_data(self.data.clone())
                } else {
                    Audit::open(&self.root)
                } {
                    Ok(audit) => DataCheck::Running(audit),
                    Err(e) => DataCheck::Error(e),
                };
                true
            }
            Input::Quit if matches!(self.data_check, DataCheck::Running(_)) => {
                self.data_check = DataCheck::Cancelled;
                false
            }
            Input::Back if matches!(self.data_check, DataCheck::Running(_)) => {
                self.data_check = DataCheck::Cancelled;
                true
            }
            Input::Up | Input::Down | Input::L | Input::R => {
                if let DataCheck::Done(audit) = &self.data_check {
                    let max = audit.failures.len().div_ceil(ROWS).saturating_sub(1);
                    if matches!(input, Input::Up | Input::L) {
                        self.ui.focus = self.ui.focus.saturating_sub(1);
                    } else {
                        self.ui.focus = (self.ui.focus + 1).min(max);
                    }
                }
                true
            }
            _ => false,
        }
    }
    pub(super) fn data_tick(&mut self) {
        let DataCheck::Running(audit) = &mut self.data_check else {
            return;
        };
        audit.step();
        if audit.done() {
            let DataCheck::Running(audit) = std::mem::take(&mut self.data_check) else {
                unreachable!()
            };
            self.data_check = DataCheck::Done(audit);
        }
    }
    pub fn data_result(&self) -> Option<(usize, usize)> {
        if let DataCheck::Done(audit) = &self.data_check {
            Some((audit.failures.len(), audit.total()))
        } else {
            None
        }
    }
    pub(super) fn render_data(&self) {
        self.interior_header(self.tr("資源管理", "Data diagnostics"));
        self.moon_panel(
            Rect {
                x: 32,
                y: 76,
                w: 896,
                h: 354,
            },
            14,
        );
        self.moon_panel(
            Rect {
                x: 32,
                y: 434,
                w: 896,
                h: 58,
            },
            12,
        );
        self.moon_round(DATA_VERIFY, 10, (25, 52, 79, 255));
        let root = self.root.to_string_lossy();
        self.media
            .text(&self.ellipsize(&root, 854, 16, 0), 48, 80, 16, 0, SILVER);
        let id: String = self.program.source_id.chars().take(16).collect();
        self.media.text(
            &format!(
                "IR v{}  ·  {} ops  ·  {id}",
                self.program.version,
                self.program.ops.len()
            ),
            48,
            103,
            14,
            0,
            SILVER,
        );
        match &self.data_check {
            DataCheck::Idle => self.media.text(
                self.tr(
                    "確認：開始校驗資源清單",
                    "Confirm to verify the asset manifest",
                ),
                64,
                151,
                22,
                0,
                WHITE,
            ),
            DataCheck::Cancelled => self.media.text(
                self.tr("已取消校驗", "Verification cancelled"),
                64,
                151,
                22,
                0,
                WHITE,
            ),
            DataCheck::Error(e) => {
                self.media.text(
                    self.tr("無法讀取資源清單", "Cannot open asset manifest"),
                    64,
                    151,
                    22,
                    0,
                    WHITE,
                );
                self.draw_wrapped(e, 48, 195, 840, 17, 0, SILVER, 5);
            }
            DataCheck::Running(audit) | DataCheck::Done(audit) => {
                let heading = if audit.done() {
                    self.tr("校驗完成", "Verification complete")
                } else {
                    self.tr("校驗中", "Checking assets")
                };
                self.media.text(
                    &format!("{heading}   {} / {}", audit.checked, audit.total()),
                    64,
                    145,
                    22,
                    0,
                    WHITE,
                );
                self.media.rect(64, 182, 832, 5, (154, 202, 246, 62));
                self.media.rect(
                    64,
                    182,
                    (832 * audit.checked / audit.total().max(1)) as i32,
                    5,
                    (180, 226, 255, 244),
                );
                if let Some(path) = audit.current() {
                    self.media
                        .text(&self.ellipsize(path, 840, 16, 0), 48, 200, 16, 0, SILVER);
                }
                let bad = audit.failures.len();
                self.media.text(
                    &format!(
                        "{}   {bad} / {}",
                        self.tr("異常項目", "Asset issues"),
                        audit.total()
                    ),
                    48,
                    228,
                    18,
                    0,
                    WHITE,
                );
                if audit.done() {
                    let pages = audit.failures.len().div_ceil(ROWS).max(1);
                    let page = self.ui.focus.min(pages - 1);
                    if pages > 1 {
                        self.media.text(
                            &format!("{}/{}  L / R", page + 1, pages),
                            784,
                            228,
                            16,
                            0,
                            SILVER,
                        );
                    }
                    for (i, failure) in audit
                        .failures
                        .iter()
                        .skip(page * ROWS)
                        .take(ROWS)
                        .enumerate()
                    {
                        let y = 259 + i as i32 * 37;
                        let problem = match failure.problem {
                            Problem::Missing => self.tr("缺少", "Missing"),
                            Problem::Unreadable => self.tr("無法讀取", "Unreadable"),
                            Problem::Size => self.tr("大小不符", "Wrong size"),
                            Problem::Checksum => self.tr("校驗不符", "Hash mismatch"),
                        };
                        self.media.text(problem, 48, y, 16, 0, (252, 211, 161));
                        self.media.text(
                            &self.ellipsize(&failure.path, 697, 16, 0),
                            211,
                            y,
                            16,
                            0,
                            SILVER,
                        );
                        self.media.line(48, y + 24, 864, (156, 198, 242, 72));
                    }
                }
            }
        }
        let save_path = format!("{}: {}", self.tr("存檔路徑", "Saves"), self.saves.display());
        self.media.text(
            &self.ellipsize(&save_path, 864, 14, 0),
            48,
            440,
            14,
            0,
            SILVER,
        );
        self.media.text(
            self.tr(
                "資料清單為唯讀，不修改存檔。",
                "Read-only check. Saves are not changed.",
            ),
            48,
            463,
            16,
            0,
            SILVER,
        );
    }
}
