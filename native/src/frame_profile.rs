//! Sparse default Vita slow-frame/switch events plus opt-in detailed windows.
//! CPU wall stages are not GPU timings or measured displayed FPS.
mod slow;
use crate::ui::Page;
pub use slow::{Screen, SlowMonitor, SlowReport, AUTO_LOG_INTERVAL_US, SLOW_FRAME_US};
#[derive(Clone, Copy, Debug, Default)]
pub struct Frame {
    pub update_us: u64,
    pub render_us: u64,
    pub present_us: u64,
    pub pace_us: u64,
}
impl Frame {
    fn total(self) -> u64 {
        self.update_us + self.render_us + self.present_us + self.pace_us
    }
}
#[cfg(any(feature = "media", feature = "native-frontend"))]
fn measured_frame(marks: [Option<std::time::Instant>; 5]) -> Option<Frame> {
    let [Some(a), Some(b), Some(c), Some(d), Some(e)] = marks else {
        return None;
    };
    if !(a <= b && b <= c && c <= d && d <= e) {
        return None;
    }
    let us = |x: std::time::Instant, y: std::time::Instant| {
        y.duration_since(x).as_micros().min(u64::MAX as u128) as u64
    };
    Some(Frame {
        update_us: us(a, b),
        render_us: us(b, c),
        present_us: us(c, d),
        pace_us: us(d, e),
    })
}
#[derive(Clone, Copy, Debug)]
pub struct Window {
    pub page: Page,
    pub frames: u64,
    pub update_us: u64,
    pub render_us: u64,
    pub present_us: u64,
    pub pace_us: u64,
    pub max_us: u64,
    pub over_33ms: u64,
    pub over_50ms: u64,
}
impl Window {
    fn new(page: Page) -> Self {
        Self {
            page,
            frames: 0,
            update_us: 0,
            render_us: 0,
            present_us: 0,
            pace_us: 0,
            max_us: 0,
            over_33ms: 0,
            over_50ms: 0,
        }
    }
    pub fn total_us(&self) -> u64 {
        self.update_us + self.render_us + self.present_us + self.pace_us
    }
    pub fn fps(&self) -> f64 {
        self.frames as f64 * 1_000_000.0 / self.total_us().max(1) as f64
    }
    fn add(&mut self, f: Frame) {
        self.frames += 1;
        self.update_us += f.update_us;
        self.render_us += f.render_us;
        self.present_us += f.present_us;
        self.pace_us += f.pace_us;
        self.max_us = self.max_us.max(f.total());
        self.over_33ms += u64::from(f.total() > 33_333);
        self.over_50ms += u64::from(f.total() > 50_000);
    }
}
pub struct Sampler {
    interval_us: u64,
    window: Option<Window>,
}
impl Sampler {
    pub fn new(interval_us: u64) -> Self {
        Self {
            interval_us,
            window: None,
        }
    }
    pub fn record(&mut self, page: Page, f: Frame) -> Option<Window> {
        let previous = if self.window.as_ref().is_some_and(|w| w.page != page) {
            self.window.take()
        } else {
            None
        };
        let w = self.window.get_or_insert_with(|| Window::new(page));
        w.add(f);
        if previous.is_some() {
            return previous;
        }
        if w.total_us() >= self.interval_us {
            self.window.take()
        } else {
            None
        }
    }
    pub fn flush(&mut self) -> Option<Window> {
        self.window.take()
    }
}
#[cfg(feature = "media")]
pub mod runtime {
    use super::*;
    use crate::{
        diagnostic_log::{self, Level},
        platform::RenderWork,
    };
    use std::time::Instant;
    pub struct Profiler {
        enabled: bool,
        sampler: Sampler,
        automatic: slow::Automatic,
        before: RenderWork,
        frame_before: RenderWork,
        page: Option<Page>,
    }
    impl Default for Profiler {
        fn default() -> Self {
            Self::new()
        }
    }
    impl Profiler {
        pub fn new() -> Self {
            #[cfg(target_os = "vita")]
            let enabled = std::path::Path::new("ux0:data/Tsukihime-classic/profile-ui").is_file();
            #[cfg(not(target_os = "vita"))]
            let enabled = std::env::var_os("BG_PROFILE_UI").is_some_and(|s| s == "1");
            Self::with_modes(enabled, cfg!(target_os = "vita") || enabled)
        }
        pub fn with_modes(enabled: bool, automatic: bool) -> Self {
            RenderWork::enable(enabled);
            if enabled {
                Self::emit(format_args!(
                    "PERF UI enabled interval_us=3000000 clock=process-stage-work; no GPU timer"
                ));
            }
            Self {
                enabled,
                sampler: Sampler::new(3_000_000),
                automatic: slow::Automatic::new(automatic),
                before: RenderWork::snapshot(),
                frame_before: RenderWork::default(),
                page: None,
            }
        }
        fn emit(args: std::fmt::Arguments<'_>) {
            diagnostic_log::write(Level::Info, args);
            #[cfg(not(target_os = "vita"))]
            eprintln!("{args}");
        }
        pub fn begin(&mut self) -> Option<Instant> {
            if !self.enabled && !self.automatic.enabled() {
                return None;
            }
            if self.enabled {
                self.frame_before = RenderWork::snapshot();
                if self.page.is_none() {
                    self.before = self.frame_before;
                }
            }
            Some(Instant::now())
        }
        pub fn mark(&self) -> Option<Instant> {
            (self.enabled || self.automatic.enabled()).then(Instant::now)
        }
        pub fn finish(
            &mut self,
            from: Screen,
            to: Screen,
            active: bool,
            marks: [Option<Instant>; 5],
        ) {
            let Some(frame) = measured_frame(marks) else {
                return;
            };
            self.automatic.record(from, to, active, frame);
            if !self.enabled {
                return;
            }
            if !active {
                if let Some(w) = self.sampler.flush() {
                    self.report(w, self.frame_before);
                }
                self.page = None;
                return;
            }
            let page = to.page;
            if self.page.is_some_and(|previous| previous != page) {
                if let Some(w) = self.sampler.flush() {
                    self.report(w, self.frame_before);
                }
            }
            self.page = Some(page);
            if let Some(w) = self.sampler.record(page, frame) {
                self.report(w, RenderWork::snapshot());
            }
        }
        fn report(&mut self, w: Window, current: RenderWork) {
            let work = current.since(self.before);
            self.before = current;
            let n = w.frames as f64 * 1000.0;
            Self::emit(format_args!("PERF UI page={:?} frames={} fps_work={:.1} avg_ms(update/render/present/pace)={:.2}/{:.2}/{:.2}/{:.2} max_ms={:.2} over33={} over50={} counters_interval={:?}", w.page,w.frames,w.fps(),w.update_us as f64/n,w.render_us as f64/n,w.present_us as f64/n,w.pace_us as f64/n,w.max_us as f64/1000.0,w.over_33ms,w.over_50ms,work));
        }
    }
    impl Drop for Profiler {
        fn drop(&mut self) {
            if self.enabled {
                if let Some(w) = self.sampler.flush() {
                    self.report(w, RenderWork::snapshot());
                }
                RenderWork::enable(false);
            }
        }
    }
}

#[cfg(all(feature = "native-frontend", not(feature = "media")))]
pub mod runtime {
    use super::*;
    use crate::diagnostic_log::{self, Level};
    use std::time::Instant;
    pub struct Profiler {
        enabled: bool,
        sampler: Sampler,
        automatic: slow::Automatic,
    }
    impl Default for Profiler {
        fn default() -> Self {
            Self::new()
        }
    }
    impl Profiler {
        pub fn new() -> Self {
            #[cfg(target_os = "vita")]
            let enabled = std::path::Path::new("ux0:data/Tsukihime-classic/profile-ui").is_file();
            #[cfg(not(target_os = "vita"))]
            let enabled = std::env::var_os("BG_PROFILE_UI").is_some_and(|s| s == "1");
            Self::with_modes(enabled, cfg!(target_os = "vita") || enabled)
        }
        pub fn with_modes(enabled: bool, automatic: bool) -> Self {
            if enabled {
                diagnostic_log::write(Level::Info,format_args!("PERF native enabled interval_us=3000000 CPUstage timings; no GPU timer/SDL counters"));
            }
            Self {
                enabled,
                sampler: Sampler::new(3_000_000),
                automatic: slow::Automatic::new(automatic),
            }
        }
        pub fn begin(&mut self) -> Option<Instant> {
            self.mark()
        }
        pub fn mark(&self) -> Option<Instant> {
            (self.enabled || self.automatic.enabled()).then(Instant::now)
        }
        fn report(window: Window) {
            let n = window.frames as f64 * 1000.0;
            diagnostic_log::write(Level::Info,format_args!("PERF native page={:?} frames={} fps_work={:.1} avg_ms(update/render/present/pace)={:.2}/{:.2}/{:.2}/{:.2} max_ms={:.2} over33={} over50={} (CPU stages, no GPU timer)",window.page,window.frames,window.fps(),window.update_us as f64/n,window.render_us as f64/n,window.present_us as f64/n,window.pace_us as f64/n,window.max_us as f64/1000.0,window.over_33ms,window.over_50ms));
        }
        pub fn finish(
            &mut self,
            from: Screen,
            to: Screen,
            active: bool,
            marks: [Option<Instant>; 5],
        ) {
            let Some(frame) = measured_frame(marks) else {
                return;
            };
            self.automatic.record(from, to, active, frame);
            if !self.enabled {
                return;
            }
            if !active {
                if let Some(window) = self.sampler.flush() {
                    Self::report(window);
                }
                return;
            }
            if let Some(window) = self.sampler.record(to.page, frame) {
                Self::report(window);
            }
        }
    }
    impl Drop for Profiler {
        fn drop(&mut self) {
            if let Some(window) = self.sampler.flush() {
                Self::report(window);
            }
        }
    }
}

#[cfg(all(test, any(feature = "media", feature = "native-frontend")))]
mod measurement_tests {
    use super::*;
    #[test]
    fn missing_or_reversed_marks_do_not_produce_fake_durations() {
        use std::time::{Duration, Instant};
        let a = Instant::now();
        let b = a + Duration::from_micros(100);
        assert!(measured_frame([Some(a), None, Some(a), Some(a), Some(a)]).is_none());
        assert!(measured_frame([Some(b), Some(a), Some(b), Some(b), Some(b)]).is_none());
        let frame = measured_frame([
            Some(a),
            Some(b),
            Some(b + Duration::from_micros(200)),
            Some(b + Duration::from_micros(500)),
            Some(b + Duration::from_micros(900)),
        ])
        .unwrap();
        assert_eq!(frame.update_us, 100);
        assert_eq!(frame.render_us, 200);
        assert_eq!(frame.present_us, 300);
        assert_eq!(frame.pace_us, 400);
    }
}
