//! Constant-size slow-event aggregation. No per-frame allocation or sink access.
use super::Frame;
use crate::ui::{Page, Ui};

pub const SLOW_FRAME_US: u64 = 50_000;
pub const AUTO_LOG_INTERVAL_US: u64 = 1_000_000;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Screen {
    pub page: Page,
    pub tab: usize,
    pub slot_page: usize,
}
impl From<&Ui> for Screen {
    fn from(ui: &Ui) -> Self {
        Self {
            page: ui.page,
            tab: ui.tab,
            slot_page: ui.slot_page,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct SlowSample {
    pub from: Screen,
    pub to: Screen,
    pub frame: Frame,
}
#[derive(Clone, Copy, Debug)]
pub struct SlowReport {
    pub slow_frames: u64,
    pub switches: u64,
    pub worst: SlowSample,
    pub last_switch: Option<(Screen, Screen)>,
}
#[derive(Default)]
pub struct SlowMonitor {
    last_report_us: Option<u64>,
    pending: Option<SlowReport>,
}
impl SlowMonitor {
    /// `active` excludes BOTH the pause boundary and the resume boundary. A
    /// system sleep must not be labeled a multi-second render/update stall.
    pub fn record(
        &mut self,
        now_us: u64,
        from: Screen,
        to: Screen,
        frame: Frame,
        active: bool,
    ) -> Option<SlowReport> {
        if !active {
            self.last_report_us = None;
            return self.flush(); // Preserve genuine pending pre-suspend work.
        }
        let slow = frame.total() > SLOW_FRAME_US;
        let switched = from != to;
        if slow || switched {
            let sample = SlowSample { from, to, frame };
            let report = self.pending.get_or_insert(SlowReport {
                slow_frames: 0,
                switches: 0,
                worst: sample,
                last_switch: None,
            });
            report.slow_frames = report.slow_frames.saturating_add(u64::from(slow));
            report.switches = report.switches.saturating_add(u64::from(switched));
            if frame.total() > report.worst.frame.total() {
                report.worst = sample;
            }
            if switched {
                report.last_switch = Some((from, to));
            }
        }
        // Also flush on a subsequent NORMAL frame: otherwise one isolated
        // stall inside the throttle window could remain invisible indefinitely.
        if self.pending.is_some()
            && self
                .last_report_us
                .is_none_or(|last| now_us.saturating_sub(last) >= AUTO_LOG_INTERVAL_US)
        {
            self.last_report_us = Some(now_us);
            self.flush()
        } else {
            None
        }
    }
    pub fn flush(&mut self) -> Option<SlowReport> {
        self.pending.take()
    }
}
impl std::fmt::Display for SlowReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let sample = self.worst;
        let work = sample.frame;
        let phases = [
            work.update_us,
            work.render_us,
            work.present_us,
            work.pace_us,
        ];
        let names = ["update", "render", "present", "pace"];
        let dominant = (0..4).max_by_key(|&i| phases[i]).unwrap_or(0);
        write!(f, "PERF UI {} slow={} switches={} worst_from={:?}(tab={},slot={}) worst_to={:?}(tab={},slot={}) total_ms={:.2} stage_ms(update/render/present/pace)={:.2}/{:.2}/{:.2}/{:.2} dominant={} last_switch={:?} (CPU wall stages; not GPU timing/FPS)",
            if self.slow_frames > 0 { "STALL" } else { "SWITCH" }, self.slow_frames, self.switches,
            sample.from.page, sample.from.tab, sample.from.slot_page, sample.to.page, sample.to.tab, sample.to.slot_page,
            work.total() as f64/1000.0, work.update_us as f64/1000.0,work.render_us as f64/1000.0,work.present_us as f64/1000.0,work.pace_us as f64/1000.0,names[dominant],self.last_switch)
    }
}

/// Runtime glue shared by native/desktop profilers. Automatic sparse events
/// are independent of opt-in detailed windows and SDL work counters.
#[cfg(any(feature = "media", feature = "native-frontend"))]
pub(super) struct Automatic {
    enabled: bool,
    origin: std::time::Instant,
    monitor: SlowMonitor,
}
#[cfg(any(feature = "media", feature = "native-frontend"))]
impl Automatic {
    pub fn new(enabled: bool) -> Self {
        if enabled {
            emit(crate::diagnostic_log::Level::Info, format_args!("PERF UI auto=on revision=ui-stall-v1 threshold_ms=50 rate_limit_ms=1000 page/tab/slot; detailed=profile-ui; CPU wall stages, not GPU timer"));
        }
        Self {
            enabled,
            origin: std::time::Instant::now(),
            monitor: SlowMonitor::default(),
        }
    }
    pub fn enabled(&self) -> bool {
        self.enabled
    }
    pub fn record(&mut self, from: Screen, to: Screen, active: bool, frame: Frame) {
        if !self.enabled {
            return;
        }
        let now = self.origin.elapsed().as_micros().min(u64::MAX as u128) as u64;
        if let Some(report) = self.monitor.record(now, from, to, frame, active) {
            Self::report(report);
        }
    }
    fn report(report: SlowReport) {
        use crate::diagnostic_log::{self, Level};
        let level = if report.slow_frames > 0 {
            Level::Warn
        } else {
            Level::Info
        };
        // These are local enqueue/write counters, NOT a delivery acknowledgement.
        if let Some(stats) = diagnostic_log::stats() {
            emit(
                level,
                format_args!(
                    "{report} queue_dropped={} sink_failures={}",
                    stats.dropped, stats.write_failures
                ),
            );
        } else {
            emit(level, format_args!("{report}"));
        }
    }
}
#[cfg(any(feature = "media", feature = "native-frontend"))]
impl Drop for Automatic {
    fn drop(&mut self) {
        if let Some(report) = self.monitor.flush() {
            Self::report(report);
        }
    }
}
#[cfg(any(feature = "media", feature = "native-frontend"))]
fn emit(level: crate::diagnostic_log::Level, args: std::fmt::Arguments<'_>) {
    crate::diagnostic_log::write(level, args);
    #[cfg(not(target_os = "vita"))]
    eprintln!("{args}");
}
