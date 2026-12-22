//! Native Vita input/time lifecycle. Game actions remain the existing 1..20
//! protocol; real audio/video is a required dependency, never a default stub.
use super::native::{Graphics, Services};
use crate::diagnostic_log::{self, Level};
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawSample {
    pub buttons: u32,
    pub lx: i32,
    pub ly: i32,
    pub touch_count: i32,
    pub touch_id: i32,
    pub touch_x: i32,
    pub touch_y: i32,
    pub lifecycle: i32,
    pub now_ms: u32,
}
impl Default for RawSample {
    fn default() -> Self {
        Self {
            buttons: 0,
            lx: 128,
            ly: 128,
            touch_count: 0,
            touch_id: 0,
            touch_x: 0,
            touch_y: 0,
            lifecycle: 0,
            now_ms: 0,
        }
    }
}
#[derive(Default)]
struct Contact {
    active: bool,
    consumed: bool,
    id: i32,
    x: i32,
    y: i32,
}
#[derive(Default)]
pub struct InputState {
    old: u32,
    next_repeat: u32,
    contact: Contact,
    suspended: bool,
    quarantine: bool,
}
const DIRECTIONS: u32 = 0xf0;
const BUTTONS: [u32; 12] = [
    0x10, 0x40, 0x80, 0x20, 0x4000, 0x2000, 8, 0x100, 0x200, 0x8000, 1, 0x1000,
];
impl InputState {
    pub fn sample(&mut self, raw: RawSample) -> Result<(i32, i32, i32), String> {
        if !(0..=255).contains(&raw.lx)
            || !(0..=255).contains(&raw.ly)
            || !(0..=8).contains(&raw.touch_count)
            || !matches!(raw.lifecycle, 0 | 15 | 16)
            || (raw.touch_count > 0
                && (!(0..1920).contains(&raw.touch_x)
                    || !(0..1088).contains(&raw.touch_y)
                    || !(0..=255).contains(&raw.touch_id)))
        {
            return Err("Invalid native input sample".into());
        }
        if raw.lifecycle != 0 {
            self.old = 0;
            self.contact = Contact::default();
            self.quarantine = true;
            self.suspended = raw.lifecycle == 15;
            return Ok((raw.lifecycle, 0, 0));
        }
        let mut buttons = raw.buttons;
        if raw.lx < 64 {
            buttons |= 0x80;
        }
        if raw.lx > 192 {
            buttons |= 0x20;
        }
        if raw.ly < 64 {
            buttons |= 0x10;
        }
        if raw.ly > 192 {
            buttons |= 0x40;
        }
        if self.suspended {
            return Ok((0, 0, 0));
        }
        if self.quarantine {
            if buttons & 0xffff == 0 && raw.touch_count == 0 {
                self.quarantine = false;
            }
            return Ok((0, 0, 0));
        }
        let mut pressed = buttons & !self.old;
        if buttons != self.old {
            self.next_repeat = raw.now_ms.wrapping_add(350);
        } else if raw.now_ms.wrapping_sub(self.next_repeat) as i32 >= 0 {
            pressed = buttons & DIRECTIONS;
            self.next_repeat = raw.now_ms.wrapping_add(100);
        }
        self.old = buttons;
        // Track release even if a simultaneous physical button has priority.
        // Otherwise a contact tail could be reinterpreted on a later poll.
        let mut touch = (0, 0, 0);
        if raw.touch_count > 0 {
            let (x, y) = (raw.touch_x / 2, raw.touch_y * 544 / 1088);
            if !self.contact.active {
                self.contact = Contact {
                    active: true,
                    consumed: false,
                    id: raw.touch_id,
                    x,
                    y,
                };
            } else if self.contact.id != raw.touch_id {
                self.contact.consumed = true;
            } else if !self.contact.consumed
                && x - self.contact.x >= 120
                && (y - self.contact.y).abs() <= 90
            {
                self.contact.consumed = true;
                touch = (19, 0, 0);
            }
        } else if self.contact.active {
            if !self.contact.consumed {
                touch = (14, self.contact.x, self.contact.y);
            }
            self.contact = Contact::default();
        }
        if let Some(index) = BUTTONS.iter().position(|bit| pressed & bit != 0) {
            Ok((index as i32 + 1, 0, 0))
        } else {
            Ok(touch)
        }
    }
}
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ClockReport {
    pub rc: [i32; 4],
    pub actual: [i32; 4],
}
impl ClockReport {
    pub const REQUESTED: [i32; 4] = [444, 222, 222, 111];
    pub fn needs_warning(&self) -> bool {
        self.rc.iter().any(|n| *n < 0) || self.actual != Self::REQUESTED
    }
    fn log(&self, reason: &str) {
        diagnostic_log::write(
            if self.needs_warning() {
                Level::Warn
            } else {
                Level::Info
            },
            format_args!(
                "CLOCK {reason} cpu/gpu/bus/xbar requested_mhz={:?} rc={:?} actual_mhz={:?}",
                Self::REQUESTED,
                self.rc,
                self.actual
            ),
        );
    }
}
/// Actual Vita implementation is below. Host tests inject failures explicitly.
pub trait SystemIo {
    /// An unsuccessful open must release its own partially acquired state.
    fn open(&mut self) -> Result<(), String>;
    fn close(&mut self);
    fn sample(&mut self) -> Result<Option<RawSample>, String>;
    fn ticks(&self) -> u32;
    fn delay_ms(&mut self, ms: u32) -> Result<(), String>;
    fn clocks(&mut self) -> ClockReport;
}
pub struct System<I: SystemIo> {
    io: I,
    input: InputState,
}
impl<I: SystemIo> System<I> {
    pub fn open(mut io: I) -> Result<Self, String> {
        io.open()?;
        io.clocks().log("boot");
        Ok(Self {
            io,
            input: InputState::default(),
        })
    }
    pub fn poll(&mut self) -> Result<(i32, i32, i32), String> {
        let Some(raw) = self.io.sample()? else {
            return Ok((0, 0, 0));
        };
        let event = self.input.sample(raw)?;
        if event.0 == 16 {
            self.io.clocks().log("resume");
        }
        Ok(event)
    }
    pub fn ticks(&self) -> u32 {
        self.io.ticks()
    }
    pub fn delay(&mut self, ms: i32) -> Result<(), String> {
        if ms > 0 {
            self.io.delay_ms(ms as u32)
        } else {
            Ok(())
        }
    }
}
impl<I: SystemIo> Drop for System<I> {
    fn drop(&mut self) {
        self.io.close();
    }
}

/// Complete audio/video state contract. There are intentionally no default
/// no-op methods; production must provide the real decoder/output/player owner.
pub trait Multimedia {
    fn check_error(&self) -> Result<(), String>;
    fn music(&mut self, path: &str, fade_ms: i32) -> Result<(), String>;
    fn ambient(&mut self, path: &str, fade_ms: u32) -> Result<(), String>;
    fn effect(&mut self, path: &str) -> Result<(), String>;
    fn audio(&mut self, code: i32, value: f64) -> Result<(), String>;
    fn title_movie(&mut self, kind: i32, graphics: &mut dyn Graphics) -> Result<bool, String>;
    fn stop_title_movie(&mut self) -> Result<(), String>;
    fn audio_focus(&mut self, resume: bool) -> Result<(), String>;
    fn music_path(&self) -> Option<String>;
    fn music_paused(&self) -> bool;
    fn ambient_paused(&self) -> bool;
    fn pause_ambient(&mut self, pause: bool) -> Result<(), String>;
    fn music_active(&self) -> bool;
    fn ambient_active(&self) -> bool;
    fn music_duration(&self) -> Option<f64>;
    fn music_position(&self) -> f64;
    fn ambient_position(&self) -> f64;
    fn seek_music(&mut self, position: f64) -> Result<(), String>;
    fn seek_ambient(&mut self, position: f64) -> Result<(), String>;
    fn restore_loops(
        &mut self,
        music: &str,
        ambient: &str,
        music_pos: Option<f64>,
        ambient_pos: Option<f64>,
    ) -> Result<(), String>;
}

pub struct NativeServices<M: Multimedia, I: SystemIo> {
    media: M,
    system: System<I>,
    fault: Option<String>,
}
impl<M: Multimedia, I: SystemIo> NativeServices<M, I> {
    pub fn open(io: I, media: M) -> Result<Self, String> {
        Ok(Self {
            system: System::open(io)?,
            media,
            fault: None,
        })
    }
    fn latch<T: Default>(&mut self, result: Result<T, String>) -> T {
        match result {
            Ok(value) => value,
            Err(error) => {
                self.fault.get_or_insert(error);
                T::default()
            }
        }
    }
}
impl<M: Multimedia, I: SystemIo> Services for NativeServices<M, I> {
    fn check_error(&self) -> Result<(), String> {
        if let Some(error) = &self.fault {
            return Err(error.clone());
        }
        self.media.check_error()
    }
    // GXM's bounded display queue and its callback already own vblank pacing.
    // Do not add an unconditional sleep/vblank here (would double pace frames).
    fn pace_frame(&mut self) -> Result<(), String> {
        self.check_error()
    }
    fn delay(&mut self, ms: i32) {
        let result = self.system.delay(ms);
        self.latch(result);
    }
    fn ticks(&mut self) -> u32 {
        self.system.ticks()
    }
    fn poll(&mut self, _title_hover: bool) -> (i32, i32, i32) {
        if self.check_error().is_err() {
            return (0, 0, 0);
        }
        let result = self.system.poll();
        self.latch(result)
    }
    fn slot_direction_held(&self) -> bool {
        self.system.input.old & 0x50 != 0
    }
    fn music(&mut self, path: &str, fade_ms: i32) -> Result<(), String> {
        self.media.music(path, fade_ms)
    }
    fn ambient(&mut self, path: &str, fade_ms: u32) -> Result<(), String> {
        self.media.ambient(path, fade_ms)
    }
    fn effect(&mut self, path: &str) -> Result<(), String> {
        self.media.effect(path)
    }
    fn audio(&mut self, code: i32, value: f64) -> Result<(), String> {
        self.media.audio(code, value)
    }
    fn title_movie(&mut self, kind: i32, graphics: &mut dyn Graphics) -> Result<bool, String> {
        self.media.title_movie(kind, graphics)
    }
    fn stop_title_movie(&mut self) -> Result<(), String> {
        self.media.stop_title_movie()
    }
    fn audio_focus(&mut self, resume: bool) -> Result<(), String> {
        self.media.audio_focus(resume)
    }
    fn music_path(&self) -> Option<String> {
        self.media.music_path()
    }
    fn music_paused(&self) -> bool {
        self.media.music_paused()
    }
    fn ambient_paused(&self) -> bool {
        self.media.ambient_paused()
    }
    fn pause_ambient(&mut self, pause: bool) -> Result<(), String> {
        self.media.pause_ambient(pause)
    }
    fn music_active(&self) -> bool {
        self.media.music_active()
    }
    fn ambient_active(&self) -> bool {
        self.media.ambient_active()
    }
    fn music_duration(&self) -> Option<f64> {
        self.media.music_duration()
    }
    fn music_position(&self) -> f64 {
        self.media.music_position()
    }
    fn ambient_position(&self) -> f64 {
        self.media.ambient_position()
    }
    fn seek_music(&mut self, position: f64) -> Result<(), String> {
        self.media.seek_music(position)
    }
    fn seek_ambient(&mut self, position: f64) -> Result<(), String> {
        self.media.seek_ambient(position)
    }
    fn restore_loops(
        &mut self,
        music: &str,
        ambient: &str,
        music_pos: Option<f64>,
        ambient_pos: Option<f64>,
    ) -> Result<(), String> {
        self.media
            .restore_loops(music, ambient, music_pos, ambient_pos)
    }
}

#[cfg(target_os = "vita")]
mod vita {
    use super::*;
    use std::{
        ffi::{c_char, c_void, CStr},
        marker::PhantomData,
        ptr::NonNull,
        rc::Rc,
    };
    extern "C" {
        fn ngsys_open(error: *mut c_char, capacity: usize) -> *mut c_void;
        fn ngsys_close(system: *mut c_void) -> i32;
        fn ngsys_sample(system: *mut c_void, out: *mut RawSample) -> i32;
        fn ngsys_ticks(system: *mut c_void) -> u32;
        fn ngsys_delay(system: *mut c_void, ms: u32) -> i32;
        fn ngsys_clocks(out: *mut ClockReport);
        fn ngsys_error(system: *mut c_void) -> *const c_char;
    }
    /// Non-Send UI-thread lease; C owns/restores process-global sampling state.
    #[derive(Default)]
    pub struct VitaSystemIo {
        raw: Option<NonNull<c_void>>,
        _ui_thread: PhantomData<Rc<()>>,
    }
    impl VitaSystemIo {
        fn pointer(&self) -> Result<*mut c_void, String> {
            self.raw
                .map(NonNull::as_ptr)
                .ok_or("Native system not open".into())
        }
        fn error(&self) -> String {
            unsafe {
                CStr::from_ptr(ngsys_error(
                    self.raw.map_or(std::ptr::null_mut(), NonNull::as_ptr),
                ))
                .to_string_lossy()
                .into_owned()
            }
        }
    }
    impl SystemIo for VitaSystemIo {
        fn open(&mut self) -> Result<(), String> {
            if self.raw.is_some() {
                return Err("Native system is already open".into());
            }
            let mut message = [0 as c_char; 192];
            self.raw = NonNull::new(unsafe { ngsys_open(message.as_mut_ptr(), message.len()) });
            if self.raw.is_none() {
                return Err(unsafe { CStr::from_ptr(message.as_ptr()) }
                    .to_string_lossy()
                    .into_owned());
            }
            Ok(())
        }
        fn close(&mut self) {
            if let Some(raw) = self.raw.take() {
                let rc = unsafe { ngsys_close(raw.as_ptr()) };
                if rc < 0 {
                    diagnostic_log::write(
                        Level::Error,
                        format_args!(
                            "SYSTEM close failed rc={rc}; callback context may be retained safely"
                        ),
                    );
                }
            }
        }
        fn sample(&mut self) -> Result<Option<RawSample>, String> {
            let mut raw = RawSample::default();
            match unsafe { ngsys_sample(self.pointer()?, &mut raw) } {
                n if n < 0 => Err(self.error()),
                0 => Ok(None),
                _ => Ok(Some(raw)),
            }
        }
        fn ticks(&self) -> u32 {
            unsafe { ngsys_ticks(self.raw.map_or(std::ptr::null_mut(), NonNull::as_ptr)) }
        }
        fn delay_ms(&mut self, ms: u32) -> Result<(), String> {
            if unsafe { ngsys_delay(self.pointer()?, ms) } < 0 {
                Err(self.error())
            } else {
                Ok(())
            }
        }
        fn clocks(&mut self) -> ClockReport {
            let mut report = ClockReport {
                rc: [-1; 4],
                actual: [0; 4],
            };
            unsafe { ngsys_clocks(&mut report) };
            report
        }
    }
    impl Drop for VitaSystemIo {
        fn drop(&mut self) {
            self.close();
        }
    }
}
#[cfg(target_os = "vita")]
pub use vita::VitaSystemIo;
