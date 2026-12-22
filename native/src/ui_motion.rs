//! Non-blocking menu animation clock. Story effects use a separate compositor.
use crate::ui::{Page, Rect, SETTINGS_TAB_COUNT};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Route {
    pub page: Page,
    pub tab: usize,
    pub sheet: usize,
}
impl Route {
    pub fn new(page: Page, tab: usize, sheet: usize) -> Self {
        Self { page, tab, sheet }
    }
}
#[repr(i32)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Style {
    #[default]
    Dissolve,
    Content,
    Pause,
    Resume,
    Dialog,
    GalleryOpen,
    GalleryClose,
}
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub changed: bool,
    pub alpha: i32,
    pub offset: i32,
    pub style: Style,
}
#[derive(Default)]
pub struct Motion {
    route: Option<Route>,
    busy: bool,
    started: u32,
    duration: u32,
    style: Style,
    direction: i32,
    focus_target: Option<Rect>,
    focus_from: Option<Rect>,
    focus_started: u32,
}
fn ease(elapsed: u32, duration: u32) -> f64 {
    let t = (elapsed as f64 / duration.max(1) as f64).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
impl Motion {
    /// The next frame must transition from the notice, even for an in-place save.
    pub fn after_busy(&mut self) {
        self.busy = true;
    }
    pub fn sample(&mut self, route: Route, now: u32, enabled: bool) -> Frame {
        let previous = self.route;
        let busy = std::mem::take(&mut self.busy);
        let changed = busy || previous.is_some_and(|old| old != route);
        if busy || previous != Some(route) {
            self.route = Some(route);
            self.started = now;
            self.focus_target = None;
            self.focus_from = None;
            (self.style, self.direction) =
                previous.map_or((Style::Dissolve, 0), |old| motion_between(old, route));
            self.duration = match self.style {
                Style::Dissolve => 220,
                Style::Content => 160,
                Style::Pause => 180,
                Style::Resume => 160,
                Style::Dialog => {
                    if route.page == Page::Confirm {
                        180
                    } else {
                        160
                    }
                }
                Style::GalleryOpen => 220,
                Style::GalleryClose => 200,
            };
        }
        if busy {
            self.style = Style::Dissolve;
            self.duration = 150;
        }
        if previous.is_none() || !enabled {
            self.duration = 0;
        }
        let p = if self.duration == 0 {
            1.
        } else {
            ease(now.wrapping_sub(self.started), self.duration)
        };
        Frame {
            changed,
            alpha: (255. * p).round() as i32,
            style: self.style,
            offset: match self.style {
                Style::Content => (5.0 * (1. - p)).round() as i32 * self.direction,
                Style::Pause => (5.0 * (1. - p)).round() as i32,
                Style::Resume => (4.0 * p).round() as i32,
                _ => 0,
            },
        }
    }
    pub fn focus(&mut self, target: Rect, now: u32, enabled: bool) -> Rect {
        let current = self.focus_at(now).unwrap_or(target);
        if self.focus_target != Some(target) {
            self.focus_from = Some(current);
            self.focus_target = Some(target);
            self.focus_started = now;
        }
        if !enabled {
            self.focus_from = Some(target);
            return target;
        }
        self.focus_at(now).unwrap_or(target)
    }
    fn focus_at(&self, now: u32) -> Option<Rect> {
        let to = self.focus_target?;
        let from = self.focus_from.unwrap_or(to);
        let p = ease(now.wrapping_sub(self.focus_started), 140);
        let mix = |a: i32, b: i32| (a as f64 + (b - a) as f64 * p).round() as i32;
        Some(Rect {
            x: mix(from.x, to.x),
            y: mix(from.y, to.y),
            w: mix(from.w, to.w),
            h: mix(from.h, to.h),
        })
    }
}

fn motion_between(old: Route, new: Route) -> (Style, i32) {
    use Page::*;
    let style = match (old.page, new.page) {
        (Confirm, _) | (_, Confirm) => Style::Dialog,
        (Reading, Pause) => Style::Pause,
        (Pause, Reading) => Style::Resume,
        (Gallery, Viewer) => Style::GalleryOpen,
        (Viewer, Gallery) => Style::GalleryClose,
        _ if old.page == new.page => {
            let (a, b, cycle) = if old.tab != new.tab {
                (
                    old.tab,
                    new.tab,
                    match old.page {
                        Settings => SETTINGS_TAB_COUNT,
                        Gallery => 7,
                        ChartDetail => 3,
                        _ => 0,
                    },
                )
            } else {
                (
                    old.sheet,
                    new.sheet,
                    if matches!(old.page, Save | Load) {
                        25
                    } else {
                        0
                    },
                )
            };
            let forward = if cycle > 2 && a < cycle && b < cycle {
                (b + cycle - a) % cycle <= cycle / 2
            } else {
                b >= a
            };
            return (Style::Content, if forward { 1 } else { -1 });
        }
        _ => Style::Dissolve,
    };
    (style, 0)
}

#[cfg(test)]
mod busy_tests {
    use super::*;
    #[test]
    fn busy_frame_fades_even_on_the_same_route_but_never_delays_reduced_motion() {
        let mut motion = Motion::default();
        let page = Route::new(Page::Save, 0, 0);
        motion.sample(page, 0, true);
        motion.after_busy();
        let first = motion.sample(page, 800, true);
        assert!(first.changed);
        assert_eq!(first.style, Style::Dissolve);
        assert_eq!(first.alpha, 0);
        assert!((1..255).contains(&motion.sample(page, 880, true).alpha));
        assert_eq!(motion.sample(page, 960, true).alpha, 255);
        motion.after_busy();
        assert_eq!(motion.sample(page, 970, false).alpha, 255);
    }
}
