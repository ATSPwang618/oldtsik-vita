//! Actual AvPlayer control plus synchronous GXM capture. The cache consists of
//! owned RGBA pixels in the Graphics owner, never retained decoder pointers.
use crate::{
    diagnostic_log::{self, Level},
    native_assets::MappedFrame,
    native_audio::Video,
    platform::native::Graphics,
};
pub trait Player {
    fn next(&mut self) -> Result<Option<MappedFrame<'_>>, String>;
    fn close(&mut self) -> Result<(), String>;
}
type OpenPlayer = Box<dyn FnMut(i32) -> Result<Option<Box<dyn Player>>, String>>;
pub struct TitleVideo {
    open: OpenPlayer,
    player: Option<Box<dyn Player>>,
    kind: Option<i32>,
    error: Option<String>,
    last_pts: Option<u64>,
}
impl TitleVideo {
    pub fn new(open: impl FnMut(i32) -> Result<Option<Box<dyn Player>>, String> + 'static) -> Self {
        Self {
            open: Box::new(open),
            player: None,
            kind: None,
            error: None,
            last_pts: None,
        }
    }
    #[cfg(target_os = "vita")]
    pub fn vita() -> Self {
        Self::new(|kind| {
            vita::NativePlayer::open(kind).map(|p| p.map(|p| Box::new(p) as Box<dyn Player>))
        })
    }
    fn frame_inner(&mut self, kind: i32, graphics: &mut dyn Graphics) -> Result<bool, String> {
        self.check_error()?;
        if !(0..=1).contains(&kind) {
            return Err("Invalid title movie variant".into());
        }
        if self.kind != Some(kind) {
            self.stop()?;
            graphics.clear_video();
            self.player = (self.open)(kind)?;
            self.kind = Some(kind);
            self.last_pts = None;
            if self.player.is_none() {
                diagnostic_log::write(Level::Warn,format_args!("TITLE video optional project clip absent variant={kind}; using existing still art"));
            }
        }
        let Some(player) = self.player.as_mut() else {
            return Ok(false);
        };
        if let Some(frame) = player.next()? {
            graphics.stage_video(&frame)?;
            if self.last_pts.is_none() {
                diagnostic_log::write(
                    Level::Info,
                    format_args!(
                        "TITLE native AvPlayer/GXM active variant={kind} size={:?} pts={}",
                        frame.dimensions(),
                        frame.timestamp()
                    ),
                );
            } else if self.last_pts.is_some_and(|old| frame.timestamp() < old) {
                diagnostic_log::write(
                    Level::Info,
                    format_args!(
                        "TITLE native video loop variant={kind} pts={}",
                        frame.timestamp()
                    ),
                );
            }
            self.last_pts = Some(frame.timestamp());
        }
        Ok(graphics.video_ready())
    }
}
impl Video for TitleVideo {
    fn check_error(&self) -> Result<(), String> {
        self.error.clone().map_or(Ok(()), Err)
    }
    fn frame(&mut self, kind: i32, graphics: &mut dyn Graphics) -> Result<bool, String> {
        let result = self.frame_inner(kind, graphics);
        if let Err(e) = &result {
            self.error.get_or_insert(e.clone());
        }
        result
    }
    fn stop(&mut self) -> Result<(), String> {
        self.kind = None;
        self.last_pts = None;
        if let Some(mut player) = self.player.take() {
            if let Err(error) = player.close() {
                self.error.get_or_insert(error.clone());
                return Err(error);
            }
        }
        Ok(())
    }
}
impl Drop for TitleVideo {
    fn drop(&mut self) {
        if let Err(error) = self.stop() {
            diagnostic_log::write(Level::Error, format_args!("TITLE video close: {error}"));
        }
    }
}

/// Match the established optional title-video policy: real decoding is attempted,
/// failures are observable warnings, and existing still art remains usable. Each
/// failed variant is disabled for this owner, avoiding per-frame reopen churn.
pub struct FallbackTitleVideo {
    inner: TitleVideo,
    failed: u8,
    warning: Option<String>,
    poisoned: bool,
}
impl FallbackTitleVideo {
    pub fn new(inner: TitleVideo) -> Self {
        Self {
            inner,
            failed: 0,
            warning: None,
            poisoned: false,
        }
    }
    #[cfg(target_os = "vita")]
    pub fn vita() -> Self {
        Self::new(TitleVideo::vita())
    }
    pub fn last_warning(&self) -> Option<&str> {
        self.warning.as_deref()
    }
    fn warn(&mut self, error: String) {
        diagnostic_log::write(
            Level::Warn,
            format_args!("TITLE native video fallback: {error}"),
        );
        self.warning = Some(error);
    }
}
impl Video for FallbackTitleVideo {
    fn check_error(&self) -> Result<(), String> {
        Ok(())
    }
    fn frame(&mut self, kind: i32, graphics: &mut dyn Graphics) -> Result<bool, String> {
        if !(0..=1).contains(&kind) {
            return Err("Invalid title movie variant".into());
        }
        if self.poisoned || self.failed & (1 << kind) != 0 {
            return Ok(false);
        }
        match self.inner.frame(kind, graphics) {
            Ok(ready) => Ok(ready),
            Err(error) => {
                self.failed |= 1 << kind;
                self.warn(error);
                graphics.clear_video();
                if let Err(error) = self.inner.stop() {
                    self.poisoned = true;
                    self.failed = 3;
                    self.warn(error);
                }
                // Only this optional presentation component recovers its diagnostic latch;
                // audio/system/graphics failures elsewhere remain fatal/observable.
                self.inner.error = None;
                Ok(false)
            }
        }
    }
    fn stop(&mut self) -> Result<(), String> {
        if let Err(error) = self.inner.stop() {
            self.poisoned = true;
            self.failed = 3;
            self.warn(error);
        }
        self.inner.error = None;
        Ok(())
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
    #[repr(C)]
    struct RawFrame {
        data: *const u8,
        width: u32,
        height: u32,
        bytes: usize,
        timestamp: u64,
    }
    extern "C" {
        fn ngvideo_open(kind: i32, error: *mut c_char, capacity: usize) -> *mut c_void;
        fn ngvideo_next(player: *mut c_void, out: *mut RawFrame) -> i32;
        fn ngvideo_close(player: *mut c_void) -> i32;
        fn ngvideo_release(player: *mut c_void);
        fn ngvideo_error(player: *mut c_void) -> *const c_char;
    }
    pub struct NativePlayer {
        raw: Option<NonNull<c_void>>,
        _ui: PhantomData<Rc<()>>,
    }
    impl NativePlayer {
        pub fn open(kind: i32) -> Result<Option<Self>, String> {
            if !(0..=1).contains(&kind) {
                return Err("Invalid movie variant".into());
            }
            let path = if kind == 0 {
                "app0:/thanks/title-normal.mp4"
            } else {
                "app0:/thanks/title-eclipse.mp4"
            };
            match std::fs::metadata(path) {
                Ok(meta) if meta.is_file() => (),
                Ok(_) => return Err("Native movie source is not a file".into()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
                Err(e) => return Err(format!("Native movie metadata: {e}")),
            }
            let mut message = [0 as c_char; 192];
            let raw =
                NonNull::new(unsafe { ngvideo_open(kind, message.as_mut_ptr(), message.len()) })
                    .ok_or_else(|| {
                        unsafe { CStr::from_ptr(message.as_ptr()) }
                            .to_string_lossy()
                            .into_owned()
                    })?;
            Ok(Some(Self {
                raw: Some(raw),
                _ui: PhantomData,
            }))
        }
        fn error(&self) -> String {
            unsafe {
                CStr::from_ptr(ngvideo_error(
                    self.raw.map_or(std::ptr::null_mut(), NonNull::as_ptr),
                ))
            }
            .to_string_lossy()
            .into_owned()
        }
    }
    impl Player for NativePlayer {
        fn next(&mut self) -> Result<Option<MappedFrame<'_>>, String> {
            let raw = self.raw.ok_or("Native player closed")?;
            let mut frame = RawFrame {
                data: std::ptr::null(),
                width: 0,
                height: 0,
                bytes: 0,
                timestamp: 0,
            };
            match unsafe { ngvideo_next(raw.as_ptr(), &mut frame) } {
                n if n < 0 => Err(self.error()),
                0 => Ok(None),
                _ => {
                    let frame = unsafe {
                        MappedFrame::from_raw(
                            frame.data,
                            frame.width,
                            frame.height,
                            frame.bytes,
                            frame.timestamp,
                        )
                    };
                    match frame {
                        Ok(frame) => Ok(Some(unsafe {
                            frame.with_release(raw.as_ptr(), ngvideo_release)
                        })),
                        Err(error) => {
                            unsafe { ngvideo_release(raw.as_ptr()) };
                            Err(error)
                        }
                    }
                }
            }
        }
        fn close(&mut self) -> Result<(), String> {
            if let Some(raw) = self.raw.take() {
                if unsafe { ngvideo_close(raw.as_ptr()) } < 0 {
                    return Err(unsafe { CStr::from_ptr(ngvideo_error(raw.as_ptr())) }
                        .to_string_lossy()
                        .into_owned());
                }
            }
            Ok(())
        }
    }
    impl Drop for NativePlayer {
        fn drop(&mut self) {
            if let Err(error) = self.close() {
                diagnostic_log::write(Level::Error, format_args!("TITLE {error}"));
            }
        }
    }
}
