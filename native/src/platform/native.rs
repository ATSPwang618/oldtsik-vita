//! Actual App-facing native backend. Graphics are native; platform services are
//! required dependencies, not default no-ops. Production startup is deliberately
//! not switched until a full native Services implementation exists.
use crate::{
    native_assets::{
        ImageUpload, LiveReplay, PaintOp, PaintTape, ReadbackDevice, Submission, TextureUpload,
    },
    ui::Rect,
};
use std::cell::{Cell, RefCell};

#[derive(Debug)]
pub struct FontInfo {
    pub loaded: bool,
    pub actual_face: i32,
    pub path: String,
    pub family: String,
}
/// Native input/time/audio/video/lifecycle contract. No method has a fake-success
/// default. Tests may provide a deterministic test implementation explicitly.
pub trait Services {
    fn check_error(&self) -> Result<(), String>;
    fn pace_frame(&mut self) -> Result<(), String>;
    fn delay(&mut self, ms: i32);
    fn ticks(&mut self) -> u32;
    fn poll(&mut self, title_hover: bool) -> (i32, i32, i32);
    fn slot_direction_held(&self) -> bool {
        false
    }
    fn music(&mut self, path: &str, fade_ms: i32) -> Result<(), String>;
    fn ambient(&mut self, path: &str, fade_ms: u32) -> Result<(), String>;
    fn effect(&mut self, path: &str) -> Result<(), String>;
    fn audio(&mut self, code: i32, value: f64) -> Result<(), String>;
    /// A live movie must composite into this native graphics session. Returning
    /// false means no frame is available, never "decoder not implemented".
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
/// Object-safe only at the selected platform boundary. Scene/glyph/image owners
/// remain concretely typed and frame-scoped inside LiveReplay.
pub trait Graphics {
    fn stage_video(&mut self, frame: &crate::native_assets::MappedFrame<'_>) -> Result<(), String>;
    fn video_ready(&self) -> bool;
    fn clear_video(&mut self);
    fn submit(&mut self, tape: &PaintTape, boundary: Submission) -> Result<(), String>;
    fn measure(
        &mut self,
        text: &str,
        size: i32,
        face: i32,
        story: bool,
        midline: bool,
    ) -> Result<i32, String>;
    fn has_font(&mut self, face: i32) -> bool;
    fn font_info(&mut self, face: i32, text: &str) -> Result<(i32, String, String), String>;
    fn image_info(
        &mut self,
        path: &str,
        filter: crate::native_assets::ImageFilter,
    ) -> Result<((i32, i32), i32), String>;
    fn screenshot_png(&mut self) -> Result<Vec<u8>, String>;
    fn invalidate_thumbnails(&mut self);
    fn stats(&self) -> (usize, usize);
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Capture {
    None,
    Old,
    New,
    Composing,
}
pub struct Media {
    services: RefCell<Box<dyn Services>>,
    graphics: RefCell<Box<dyn Graphics>>,
    tape: RefCell<PaintTape>,
    fault: RefCell<Option<String>>,
    capture: Cell<Capture>,
    ui: Cell<bool>,
    filter: Cell<crate::native_assets::ImageFilter>,
}
impl Media {
    #[cfg(all(target_os = "vita", feature = "native-video"))]
    pub(crate) fn diagnostic() -> Result<Self, String> {
        let data =
            crate::pak::Data::open(std::path::Path::new("app0:")).map_err(|e| e.to_string())?;
        let multimedia = crate::native_audio::NativeMultimedia::open_vita(
            data.clone(),
            crate::native_video::FallbackTitleVideo::vita(),
        )?;
        Self::open_vita(data, Some(std::path::Path::new("app0:")), None, multimedia)
    }

    /// Complete native system owner plus required real multimedia driver. No
    /// SDL startup and no replacement with the host TestServices are possible.
    #[cfg(all(target_os = "vita", feature = "native-gxm"))]
    pub fn open_vita(
        data: crate::pak::Data,
        project: Option<&std::path::Path>,
        saves: Option<&std::path::Path>,
        media: impl super::runtime::Multimedia + 'static,
    ) -> Result<Self, String> {
        let system =
            super::runtime::NativeServices::open(super::runtime::VitaSystemIo::default(), media)?;
        Self::open_gxm(data, project, saves, system)
    }

    /// Construct actual owned GXM drawing with required platform services. This
    /// does not supply or silently substitute an incomplete audio/input driver.
    #[cfg(all(target_os = "vita", feature = "native-gxm"))]
    pub fn open_gxm(
        data: crate::pak::Data,
        project: Option<&std::path::Path>,
        saves: Option<&std::path::Path>,
        services: impl Services + 'static,
    ) -> Result<Self, String> {
        let replay = crate::native_assets::NativeReplay::open_gxm(data, project, saves)?;
        Ok(Self::from_native(LiveReplay::from_replay(replay), services))
    }

    pub fn from_native(
        graphics: impl Graphics + 'static,
        services: impl Services + 'static,
    ) -> Self {
        Self {
            graphics: RefCell::new(Box::new(graphics)),
            services: RefCell::new(Box::new(services)),
            tape: Default::default(),
            fault: Default::default(),
            capture: Cell::new(Capture::None),
            ui: Cell::new(false),
            filter: Cell::new(Default::default()),
        }
    }
    fn result<T: Default>(&self, result: Result<T, String>) -> T {
        match result {
            Ok(value) => value,
            Err(e) => {
                let mut fault = self.fault.borrow_mut();
                if fault.is_none() {
                    *fault = Some(e);
                }
                T::default()
            }
        }
    }
    pub fn check_error(&self) -> Result<(), String> {
        self.fault
            .borrow()
            .clone()
            .map_or_else(|| self.services.borrow().check_error(), Err)
    }
    fn queue(&self, op: PaintOp) {
        if self.check_error().is_ok() {
            let result = self.tape.borrow_mut().push(op);
            self.result(result);
        }
    }
    fn flush(&self, boundary: Submission) -> Result<(), String> {
        self.check_error()?;
        let tape = std::mem::take(&mut *self.tape.borrow_mut()).finish()?;
        self.graphics.borrow_mut().submit(&tape, boundary)
    }
    fn flush_composition(&self, boundary: Submission) {
        let result = (|| {
            if self.capture.get() == Capture::New {
                self.flush(Submission::New)?;
                self.capture.set(Capture::Composing);
            }
            self.flush(boundary)
        })();
        self.result(result);
    }
    pub fn clear(&self, color: (i32, i32, i32)) {
        self.queue(PaintOp::Clear(color));
    }
    pub fn rect(&self, x: i32, y: i32, w: i32, h: i32, color: (i32, i32, i32, i32)) {
        self.queue(PaintOp::Rect(Rect { x, y, w, h }, color));
    }
    pub fn line(&self, x: i32, y: i32, w: i32, color: (i32, i32, i32, i32)) {
        self.queue(PaintOp::Line(x, y, w, color));
    }
    pub fn text(&self, text: &str, x: i32, y: i32, size: i32, face: i32, color: (i32, i32, i32)) {
        self.queue(PaintOp::Text {
            text: text.into(),
            x,
            y,
            size,
            face,
            color,
        });
    }
    pub(crate) fn baseline_text(
        &self,
        text: &str,
        pos: (i32, i32),
        font: (i32, i32),
        color: (i32, i32, i32),
    ) {
        self.queue(PaintOp::Baseline {
            text: text.into(),
            pos,
            font,
            color,
        });
    }
    pub(crate) fn title_highlight(&self, text: &str, x: i32, y: i32, size: i32, face: i32) {
        self.queue(PaintOp::Title {
            text: text.into(),
            x,
            y,
            size,
            face,
        });
    }
    pub(crate) fn story_glyph(
        &self,
        text: &str,
        pos: (i32, i32),
        font: (i32, i32),
        color: (i32, i32, i32),
        outline: i32,
        alpha: i32,
    ) {
        self.queue(PaintOp::Story {
            text: text.into(),
            pos,
            font,
            color,
            outline,
            alpha,
        });
    }
    pub fn has_font(&self, face: i32) -> bool {
        self.graphics.borrow_mut().has_font(face)
    }
    pub fn font_info(&self, face: i32, text: &str) -> FontInfo {
        let loaded = self.has_font(face);
        match self.graphics.borrow_mut().font_info(face, text) {
            Ok((actual_face, path, family)) => FontInfo {
                loaded,
                actual_face,
                path,
                family,
            },
            Err(_) => FontInfo {
                loaded,
                actual_face: face,
                path: String::new(),
                family: String::new(),
            },
        }
    }
    pub fn width(&self, text: &str, size: i32, face: i32) -> i32 {
        self.result(
            self.graphics
                .borrow_mut()
                .measure(text, size, face, false, false),
        )
    }
    pub(crate) fn story_width(&self, ch: char, size: i32, face: i32) -> i32 {
        self.result(
            self.graphics
                .borrow_mut()
                .measure(&ch.to_string(), size, face, true, false),
        )
    }
    pub(crate) fn text_midline(&self, text: &str, size: i32, face: i32) -> i32 {
        self.result(
            self.graphics
                .borrow_mut()
                .measure(text, size, face, false, true),
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub fn image(
        &self,
        path: &str,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        alpha: i32,
        mode: i32,
    ) -> Result<(), String> {
        self.check_error()?;
        self.graphics
            .borrow_mut()
            .image_info(path, self.filter.get())?;
        self.queue(PaintOp::Image {
            path: path.into(),
            rect: Rect { x, y, w, h },
            alpha,
            mode,
        });
        self.check_error()
    }
    pub(crate) fn stage_image(
        &self,
        path: &str,
        (x, y, w, h): (i32, i32, i32, i32),
        mode: i32,
    ) -> Result<i32, String> {
        self.check_error()?;
        let (_, luma) = self
            .graphics
            .borrow_mut()
            .image_info(path, self.filter.get())?;
        self.queue(PaintOp::Stage {
            path: path.into(),
            rect: Rect { x, y, w, h },
            mode,
            luma,
        });
        self.check_error()?;
        Ok(luma)
    }
    pub fn image_size(&self, path: &str) -> Result<(i32, i32), String> {
        self.graphics
            .borrow_mut()
            .image_info(path, self.filter.get())
            .map(|i| i.0)
    }
    pub(crate) fn button_icon(&self, icon: i32, cx: i32, y: i32) -> bool {
        if !(0..9).contains(&icon) {
            return false;
        }
        self.queue(PaintOp::Button(icon, cx, y));
        true
    }
    pub fn wait_cursor(&self, bounds: Rect, frame: i32, turning: bool) -> bool {
        if !(0..105).contains(&frame)
            || !self
                .graphics
                .borrow_mut()
                .image_info(
                    "gui/remake-wait-cursor.png",
                    crate::native_assets::ImageFilter::default(),
                )
                .is_ok_and(|(size, _)| size == (210, 182))
        {
            return false;
        }
        self.queue(PaintOp::Cursor(bounds, frame, turning));
        true
    }
    pub(crate) fn reading_veil(&self, alpha: i32) {
        self.queue(PaintOp::Veil(alpha));
    }
    pub(crate) fn record(&self, x: i32, y: i32, r: i32) {
        self.queue(PaintOp::Record(x, y, r));
    }
    pub fn filter(&self, mono: Option<(i32, i32, i32)>, ambient: (i32, i32, i32)) {
        let byte =
            |v: i32| u8::try_from(v).map_err(|_| "Invalid native filter component".to_owned());
        let rgb = |c: (i32, i32, i32)| -> Result<[u8; 3], String> {
            Ok([byte(c.0)?, byte(c.1)?, byte(c.2)?])
        };
        let result = (|| {
            Ok(crate::native_assets::ImageFilter {
                mono: mono.map(rgb).transpose()?,
                ambient: rgb(ambient)?,
            })
        })();
        match result {
            Ok(filter) => {
                self.filter.set(filter);
                self.queue(PaintOp::Filter(mono, ambient));
            }
            Err(e) => self.result(Err::<(), _>(e)),
        }
    }
    pub fn clip(&self, enabled: bool, x: i32, y: i32, w: i32, h: i32) {
        self.queue(PaintOp::Clip(enabled.then_some(Rect { x, y, w, h })));
    }
    pub fn ui_begin(&self, changed: bool, modal: bool) -> bool {
        if self.ui.replace(true) {
            self.result(Err::<(), _>("Nested native UI begin".into()));
            return false;
        }
        self.queue(PaintOp::UiBegin { changed, modal });
        true
    }
    pub(crate) fn ui_end_styled(
        &self,
        frame: crate::ui_motion::Frame,
        artwork: Option<(String, Rect)>,
    ) {
        if !self.ui.replace(false) {
            self.result(Err::<(), _>("Unmatched native UI end".into()));
            return;
        }
        self.queue(PaintOp::UiEnd { frame, artwork });
        self.result(self.flush(Submission::Frame));
    }
    pub fn transition_begin(&self) -> Result<(), String> {
        self.check_error()?;
        if self.capture.get() != Capture::None
            || self.ui.get()
            || !self.tape.borrow().operations().is_empty()
        {
            return Err("Nested or unflushed native transition begin".into());
        }
        self.capture.set(Capture::Old);
        Ok(())
    }
    pub fn transition_new(&self) {
        let result = if self.capture.get() != Capture::Old {
            Err("Native transition_new without old scene".into())
        } else {
            self.flush(Submission::Old)
        };
        if result.is_ok() {
            self.capture.set(Capture::New);
        }
        self.result(result);
    }
    pub fn transition_frame(&self, p: f64) {
        self.flush_composition(Submission::Dissolve(p));
    }
    pub(crate) fn transition_scroll_frame(
        &self,
        offset: (i32, i32),
        pillars: Option<u8>,
        full: (bool, bool),
    ) {
        self.flush_composition(Submission::Scroll(offset, pillars, full));
    }
    pub(crate) fn transition_mask_frame(
        &self,
        horizontal: bool,
        pillars: Option<u8>,
        coverage: &[u8; 960],
    ) {
        self.flush_composition(Submission::Mask(horizontal, pillars, Box::new(*coverage)));
    }
    pub fn shake(&self, x: i32, y: i32) {
        self.flush_composition(Submission::Shake(x, y));
    }
    pub fn transition_end(&self) {
        self.result(self.flush(Submission::End));
        self.capture.set(Capture::None);
    }
    pub fn present(&self) {
        let result = (|| {
            if !self.tape.borrow().operations().is_empty() {
                self.flush(if self.capture.get() == Capture::Composing {
                    Submission::Overlay
                } else {
                    Submission::Frame
                })?;
            }
            self.flush(Submission::Present)
        })();
        self.result(result);
    }
    pub fn screenshot(&self, path: &str) -> Result<(), String> {
        self.check_error()?;
        if !self.tape.borrow().operations().is_empty() {
            self.flush(if self.capture.get() == Capture::Composing {
                Submission::Overlay
            } else {
                Submission::Frame
            })?;
        }
        let png = self.graphics.borrow_mut().screenshot_png()?;
        crate::save::write_atomic(std::path::Path::new(path), &png)?;
        self.graphics.borrow_mut().invalidate_thumbnails();
        Ok(())
    }
    pub fn stats(&self) -> (usize, usize) {
        self.graphics.borrow().stats()
    }
    pub fn pace_frame(&self) {
        self.result(self.services.borrow_mut().pace_frame());
    }
    pub fn delay(&self, ms: i32) {
        self.services.borrow_mut().delay(ms);
    }
    pub fn ticks(&self) -> u32 {
        self.services.borrow_mut().ticks()
    }
    pub fn poll(&self) -> (i32, i32, i32) {
        self.poll_with_title_hover(false)
    }
    pub(crate) fn slot_direction_held(&self) -> bool {
        self.services.borrow().slot_direction_held()
    }
    pub(crate) fn poll_with_title_hover(&self, enabled: bool) -> (i32, i32, i32) {
        self.services.borrow_mut().poll(enabled)
    }
    pub fn music(&self, path: &str, fade: i32) -> Result<(), String> {
        self.services.borrow_mut().music(path, fade)
    }
    pub fn ambient(&self, path: &str) -> Result<(), String> {
        self.ambient_fade(path, 0)
    }
    pub fn ambient_fade(&self, path: &str, fade: u32) -> Result<(), String> {
        self.services.borrow_mut().ambient(path, fade)
    }
    pub fn effect(&self, path: &str) -> Result<(), String> {
        self.services.borrow_mut().effect(path)
    }
    pub fn audio(&self, code: i32, value: f64) {
        self.result(self.services.borrow_mut().audio(code, value));
    }
    pub fn title_movie(&self, kind: i32) -> bool {
        let result = self
            .services
            .borrow_mut()
            .title_movie(kind, self.graphics.borrow_mut().as_mut());
        let ready = self.result(result);
        if ready {
            if !self.graphics.borrow().video_ready() {
                self.result(Err::<(), _>(
                    "Player reported video without retained frame".into(),
                ));
                return false;
            }
            self.queue(PaintOp::Video);
        }
        ready
    }
    pub fn stop_title_movie(&self) {
        self.result(self.services.borrow_mut().stop_title_movie());
        self.graphics.borrow_mut().clear_video();
    }
    pub fn audio_focus(&self, resume: bool) {
        self.result(self.services.borrow_mut().audio_focus(resume));
    }
    pub fn music_path(&self) -> Option<String> {
        self.services.borrow().music_path()
    }
    pub fn music_paused(&self) -> bool {
        self.services.borrow().music_paused()
    }
    pub fn ambient_paused(&self) -> bool {
        self.services.borrow().ambient_paused()
    }
    pub fn pause_ambient(&self, pause: bool) {
        self.result(self.services.borrow_mut().pause_ambient(pause));
    }
    pub fn music_active(&self) -> bool {
        self.services.borrow().music_active()
    }
    pub(crate) fn ambient_active(&self) -> bool {
        self.services.borrow().ambient_active()
    }
    pub fn music_duration(&self) -> Option<f64> {
        self.services.borrow().music_duration()
    }
    pub fn music_position(&self) -> f64 {
        self.services.borrow().music_position()
    }
    pub fn ambient_position(&self) -> f64 {
        self.services.borrow().ambient_position()
    }
    pub fn seek_music(&self, p: f64) -> Result<(), String> {
        self.services.borrow_mut().seek_music(p)
    }
    pub(crate) fn seek_ambient(&self, p: f64) -> Result<(), String> {
        self.services.borrow_mut().seek_ambient(p)
    }
    pub fn restore_loops(
        &self,
        music: &str,
        ambient: &str,
        mp: Option<f64>,
        ap: Option<f64>,
    ) -> Result<(), String> {
        self.services
            .borrow_mut()
            .restore_loops(music, ambient, mp, ap)
    }
}
impl<
        T: TextureUpload,
        I: ImageUpload,
        R: ReadbackDevice + crate::native_assets::VideoDevice + Clone,
    > Graphics for LiveReplay<T, I, R>
{
    fn stage_video(&mut self, frame: &crate::native_assets::MappedFrame<'_>) -> Result<(), String> {
        LiveReplay::stage_video(self, frame)
    }
    fn video_ready(&self) -> bool {
        LiveReplay::video_ready(self)
    }
    fn clear_video(&mut self) {
        LiveReplay::clear_video(self)
    }
    fn submit(&mut self, tape: &PaintTape, boundary: Submission) -> Result<(), String> {
        LiveReplay::submit(self, tape, boundary)
    }
    fn measure(
        &mut self,
        text: &str,
        size: i32,
        face: i32,
        story: bool,
        midline: bool,
    ) -> Result<i32, String> {
        LiveReplay::measure(self, text, size, face, story, midline)
    }
    fn has_font(&mut self, face: i32) -> bool {
        LiveReplay::has_font(self, face)
    }
    fn font_info(&mut self, face: i32, text: &str) -> Result<(i32, String, String), String> {
        LiveReplay::font_info(self, face, text)
    }
    fn image_info(
        &mut self,
        path: &str,
        filter: crate::native_assets::ImageFilter,
    ) -> Result<((i32, i32), i32), String> {
        LiveReplay::image_info(self, path, filter)
    }
    fn screenshot_png(&mut self) -> Result<Vec<u8>, String> {
        LiveReplay::screenshot_png(self)
    }
    fn invalidate_thumbnails(&mut self) {
        LiveReplay::invalidate_thumbnails(self)
    }
    fn stats(&self) -> (usize, usize) {
        LiveReplay::stats(self)
    }
}
