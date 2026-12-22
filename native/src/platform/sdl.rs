//! Safe, small interface to the SDL bridge. No gameplay logic in the C layer.
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int};
extern "C" {
    fn bg_native_clocks_apply(reason: *const c_char);
    fn bg_profile_ui(enabled: c_int);
    fn bg_render_work(out: *mut RenderWork);
    #[cfg(feature = "test-input")]
    fn bg_test_poll_vita(native_code: c_int) -> c_int;
    #[cfg(feature = "test-input")]
    fn bg_test_channel_playing(channel: c_int) -> c_int;
    #[cfg(feature = "test-input")]
    fn bg_inject_event(kind: c_int, code: c_int, repeat: c_int);
    #[cfg(feature = "test-input")]
    fn bg_test_classify_touch_delta(dx: c_int, dy: c_int) -> c_int;
    #[cfg(feature = "test-input")]
    fn bg_inject_tap(x: c_int, y: c_int);
    #[cfg(feature = "test-input")]
    fn bg_inject_hover(x: c_int, y: c_int);
    #[cfg(feature = "test-input")]
    fn bg_test_touch_sample(
        pressed: c_int,
        id: c_int,
        tx: c_int,
        ty: c_int,
        x: *mut c_int,
        y: *mut c_int,
    ) -> c_int;
    #[cfg(feature = "test-input")]
    fn bg_test_transition_rgb(incoming: c_int, x: c_int, y: c_int, rgb: *mut u8) -> c_int;
    fn bg_init(root: *const c_char, packed: c_int) -> c_int;
    fn bg_pack_open(path: *const c_char, index: *const std::ffi::c_void, size: u64) -> c_int;
    fn bg_pack_close();
    fn bg_button_atlas(bytes: *const u8, size: c_int);
    fn bg_button_icon(icon: c_int, cx: c_int, y: c_int) -> c_int;
    fn bg_init_diagnostic() -> c_int;
    fn bg_quit_diagnostic();
    fn bg_error() -> *const c_char;
    fn bg_clear(r: c_int, g: c_int, b: c_int);
    fn bg_rect(x: c_int, y: c_int, w: c_int, h: c_int, r: c_int, g: c_int, b: c_int, a: c_int);
    fn bg_reading_veil(alpha: c_int);
    fn bg_wait_cursor(
        x: c_int,
        y: c_int,
        w: c_int,
        h: c_int,
        frame: c_int,
        turning: c_int,
    ) -> c_int;
    fn bg_line(x: c_int, y: c_int, w: c_int, r: c_int, g: c_int, b: c_int, a: c_int);
    fn bg_text(
        text: *const c_char,
        x: c_int,
        y: c_int,
        size: c_int,
        face: c_int,
        r: c_int,
        g: c_int,
        b: c_int,
    );
    fn bg_has_font(face: c_int) -> c_int;
    fn bg_font_actual(face: c_int, text: *const c_char) -> c_int;
    fn bg_font_path(face: c_int) -> *const c_char;
    fn bg_font_family(face: c_int) -> *const c_char;
    fn bg_ui_begin(changed: c_int, modal: c_int) -> c_int;
    fn bg_ui_end_styled(
        alpha: c_int,
        offset: c_int,
        style: c_int,
        geometry: *const c_int,
        artwork: *const c_char,
    );
    fn bg_baseline_text(
        text: *const c_char,
        x: c_int,
        y: c_int,
        size: c_int,
        face: c_int,
        r: c_int,
        g: c_int,
        b: c_int,
    );
    fn bg_story_glyph(
        text: *const c_char,
        x: c_int,
        baseline: c_int,
        size: c_int,
        face: c_int,
        r: c_int,
        g: c_int,
        b: c_int,
        outline: c_int,
        alpha: c_int,
    );
    fn bg_measure(text: *const c_char, size: c_int, face: c_int) -> c_int;
    fn bg_title_text(text: *const c_char, x: c_int, y: c_int, size: c_int, face: c_int);
    fn bg_text_midline(text: *const c_char, size: c_int, face: c_int) -> c_int;
    fn bg_ui_measure(text: *const c_char, size: c_int, face: c_int) -> c_int;
    fn bg_image(
        png: *const u8,
        bytes: c_int,
        path: *const c_char,
        x: c_int,
        y: c_int,
        w: c_int,
        h: c_int,
        alpha: c_int,
        mode: c_int,
    ) -> c_int;
    fn bg_stage_image(
        path: *const c_char,
        x: c_int,
        y: c_int,
        w: c_int,
        h: c_int,
        mode: c_int,
    ) -> c_int;
    fn bg_present();
    fn bg_frame_pace();
    fn bg_delay(ms: c_int);
    fn bg_ticks() -> u32;
    fn bg_slot_direction_held() -> c_int;
    fn bg_poll(x: *mut c_int, y: *mut c_int, title_hover: c_int) -> c_int;
    fn bg_screenshot(path: *const c_char) -> c_int;
    fn bg_quit();
    fn bg_title_movie(kind: c_int) -> c_int;
    fn bg_title_movie_stop();
    fn bg_music(path: *const c_char, fade_ms: c_int) -> c_int;
    fn bg_ambient(path: *const c_char) -> c_int;
    fn bg_effect(path: *const c_char) -> c_int;
    fn bg_audio_control(code: c_int, value: f64);
    fn bg_audio_focus(resume: c_int);
    fn bg_music_position() -> f64;
    fn bg_music_duration() -> f64;
    fn bg_music_active() -> c_int;
    fn bg_music_path() -> *const c_char;
    fn bg_music_paused() -> c_int;
    fn bg_ambient_paused() -> c_int;
    fn bg_pause_ambient(pause: c_int);
    fn bg_record(x: c_int, y: c_int, radius: c_int);
    fn bg_ambient_position() -> f64;
    fn bg_ambient_fade(path: *const c_char, fade_ms: c_int) -> c_int;
    fn bg_music_seek(position: f64) -> c_int;
    fn bg_ambient_seek(position: f64) -> c_int;
    fn bg_ambient_active() -> c_int;
    fn bg_restore_loops(
        music: *const c_char,
        ambient: *const c_char,
        music_pos: f64,
        ambient_pos: f64,
    ) -> c_int;
    #[cfg(feature = "test-input")]
    fn bg_test_music_fading() -> c_int;
    #[cfg(feature = "test-input")]
    fn bg_test_ambient_fading() -> c_int;
    #[cfg(feature = "test-input")]
    fn bg_test_halt_channel(channel: c_int);
    #[cfg(feature = "test-input")]
    fn bg_test_ambient_prefix() -> u32;
    #[cfg(feature = "test-input")]
    fn bg_test_music_paused() -> c_int;
    #[cfg(feature = "test-input")]
    fn bg_test_music_volume() -> c_int;
    #[cfg(feature = "test-input")]
    fn bg_test_channel_volume(channel: c_int) -> c_int;

    fn bg_stats(images: *mut usize, text: *mut usize);
    fn bg_shake_frame(x: c_int, y: c_int);
    fn bg_transition_begin() -> c_int;
    fn bg_transition_new();
    fn bg_transition_frame(p: f64);
    fn bg_transition_scroll_frame(
        dx: c_int,
        dy: c_int,
        pillars_alpha: c_int,
        old_full: c_int,
        new_full: c_int,
    );
    fn bg_transition_mask_frame(horizontal: c_int, pillars_alpha: c_int, coverage: *const u8);
    fn bg_transition_end();
    fn bg_filter(r: c_int, g: c_int, b: c_int, ar: c_int, ag: c_int, ab: c_int);
    fn bg_stage_clip(enabled: c_int, x: c_int, y: c_int, w: c_int, h: c_int);
    fn bg_image_size(path: *const c_char, w: *mut c_int, h: *mut c_int) -> c_int;

}
fn c(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap()
}
pub fn error() -> String {
    unsafe { CStr::from_ptr(bg_error()).to_string_lossy().into_owned() }
}
#[derive(Debug)]
pub struct FontInfo {
    pub loaded: bool,
    pub actual_face: i32,
    pub path: String,
    pub family: String,
}
/// Opt-in cumulative work counts, not hardware frame-time measurements.
#[repr(C)]
#[derive(Default, Clone, Copy, Debug, serde::Serialize)]
pub struct RenderWork {
    pub font_reads: u64,
    pub font_read_bytes: u64,
    pub font_opens: u64,
    pub cmap_checks: u64,
    pub measure_calls: u64,
    pub metric_calls: u64,
    pub rasterizations: u64,
    pub text_draws: u64,
    pub image_loads: u64,
    pub ui_passes: u64,
    pub ui_copies: u64,
}
impl RenderWork {
    pub fn enable(enabled: bool) {
        unsafe {
            bg_profile_ui(enabled.into());
        }
    }
    pub fn snapshot() -> Self {
        let mut out = Self::default();
        unsafe {
            bg_render_work(&mut out);
        }
        out
    }
    pub fn since(self, old: Self) -> Self {
        Self {
            font_reads: self.font_reads.wrapping_sub(old.font_reads),
            font_read_bytes: self.font_read_bytes.wrapping_sub(old.font_read_bytes),
            font_opens: self.font_opens.wrapping_sub(old.font_opens),
            cmap_checks: self.cmap_checks.wrapping_sub(old.cmap_checks),
            measure_calls: self.measure_calls.wrapping_sub(old.measure_calls),
            metric_calls: self.metric_calls.wrapping_sub(old.metric_calls),
            rasterizations: self.rasterizations.wrapping_sub(old.rasterizations),
            text_draws: self.text_draws.wrapping_sub(old.text_draws),
            image_loads: self.image_loads.wrapping_sub(old.image_loads),
            ui_passes: self.ui_passes.wrapping_sub(old.ui_passes),
            ui_copies: self.ui_copies.wrapping_sub(old.ui_copies),
        }
    }
}
#[cfg(feature = "native-assets")]
type PaintFilter = (Option<(i32, i32, i32)>, (i32, i32, i32));
pub struct Media {
    diagnostic: bool,
    #[cfg(feature = "native-assets")]
    paint_record: std::cell::RefCell<Option<crate::native_assets::PaintTape>>,
    #[cfg(feature = "native-assets")]
    paint_filter: std::cell::Cell<PaintFilter>,
    _pack_owner: Option<Box<crate::pak::Data>>,
}
impl Media {
    pub fn check_error(&self) -> Result<(), String> {
        Ok(())
    }
    /// Transitional integration: keep the actual SDL reference rendering, but
    /// also own all observed paint commands for native replay. No audio/input or
    /// game state is replayed. Disabled builds incur no recording fields/work.
    #[cfg(feature = "native-assets")]
    pub fn capture_paint(
        &self,
        draw: impl FnOnce() -> Result<(), String>,
    ) -> Result<crate::native_assets::PaintTape, String> {
        if self.paint_record.borrow().is_some() {
            return Err("Nested paint capture is not allowed".into());
        }
        *self.paint_record.borrow_mut() = Some(Default::default());
        struct Guard<'a>(&'a std::cell::RefCell<Option<crate::native_assets::PaintTape>>);
        impl Drop for Guard<'_> {
            fn drop(&mut self) {
                self.0.borrow_mut().take();
            }
        }
        let guard = Guard(&self.paint_record);
        let (mono, ambient) = self.paint_filter.get();
        self.record_paint(|| crate::native_assets::PaintOp::Filter(mono, ambient));
        draw()?;
        let tape = self.paint_record.borrow_mut().take().unwrap();
        drop(guard);
        tape.finish()
    }
    #[cfg(feature = "native-assets")]
    fn record_paint(&self, op: impl FnOnce() -> crate::native_assets::PaintOp) {
        if let Some(tape) = self.paint_record.borrow_mut().as_mut() {
            let _ = tape.push(op());
        }
    }
    #[cfg(feature = "native-assets")]
    fn record_paint_error(&self, error: String) {
        if let Some(tape) = self.paint_record.borrow_mut().as_mut() {
            tape.fail(error);
        }
    }
    pub fn apply_default_clocks() {
        unsafe {
            bg_native_clocks_apply(c"boot".as_ptr());
        }
    }
    pub fn font_info(&self, face: i32, text: &str) -> FontInfo {
        unsafe {
            FontInfo {
                loaded: bg_has_font(face) != 0,
                actual_face: bg_font_actual(face, c(text).as_ptr()),
                path: CStr::from_ptr(bg_font_path(face))
                    .to_string_lossy()
                    .into_owned(),
                family: CStr::from_ptr(bg_font_family(face))
                    .to_string_lossy()
                    .into_owned(),
            }
        }
    }
    pub fn ui_begin(&self, changed: bool, modal: bool) -> bool {
        let captured = unsafe { bg_ui_begin(changed.into(), modal.into()) != 0 };
        #[cfg(feature = "native-assets")]
        if captured {
            self.record_paint(|| crate::native_assets::PaintOp::UiBegin { changed, modal });
        }
        captured
    }
    #[cfg(feature = "test-input")]
    pub fn ui_end(&self, alpha: i32, offset: i32) {
        #[cfg(feature = "native-assets")]
        self.record_paint(|| crate::native_assets::PaintOp::UiEnd {
            frame: crate::ui_motion::Frame {
                changed: false,
                alpha,
                offset,
                style: crate::ui_motion::Style::Dissolve,
            },
            artwork: None,
        });
        unsafe { bg_ui_end_styled(alpha, offset, 0, std::ptr::null(), std::ptr::null()) }
    }
    #[cfg(feature = "test-input")]
    pub fn test_ui_end_frame(&self, frame: crate::ui_motion::Frame) {
        self.ui_end_styled(frame, None);
    }
    pub(crate) fn ui_end_styled(
        &self,
        frame: crate::ui_motion::Frame,
        geometry: Option<(String, crate::ui::Rect)>,
    ) {
        #[cfg(feature = "native-assets")]
        self.record_paint(|| crate::native_assets::PaintOp::UiEnd {
            frame,
            artwork: geometry.clone(),
        });
        let (art, bounds) = geometry.map_or((None, None), |(art, r)| {
            (Some(c(&art)), Some([r.x, r.y, r.w, r.h]))
        });
        unsafe {
            bg_ui_end_styled(
                frame.alpha,
                frame.offset,
                frame.style as i32,
                bounds.as_ref().map_or(std::ptr::null(), |g| g.as_ptr()),
                art.as_ref().map_or(std::ptr::null(), |p| p.as_ptr()),
            )
        }
    }
    #[cfg(feature = "test-input")]
    pub fn test_channel_playing(&self, channel: i32) -> bool {
        unsafe { bg_test_channel_playing(channel) != 0 }
    }
    #[cfg(feature = "test-input")]
    pub fn test_poll_vita(&self, native_code: i32) -> i32 {
        unsafe { bg_test_poll_vita(native_code) }
    }
    #[cfg(feature = "test-input")]
    pub fn inject_event(&self, kind: i32, code: i32, repeat: bool) {
        unsafe { bg_inject_event(kind, code, repeat as i32) }
    }
    #[cfg(feature = "test-input")]
    pub fn classify_touch_delta(dx: i32, dy: i32) -> bool {
        unsafe { bg_test_classify_touch_delta(dx, dy) != 0 }
    }
    #[cfg(feature = "test-input")]
    pub fn test_touch_sample(pressed: bool, id: i32, tx: i32, ty: i32) -> (i32, i32, i32) {
        let (mut x, mut y) = (0, 0);
        let code = unsafe { bg_test_touch_sample(pressed.into(), id, tx, ty, &mut x, &mut y) };
        (code, x, y)
    }
    #[cfg(feature = "test-input")]
    pub fn inject_tap(&self, x: i32, y: i32) {
        unsafe { bg_inject_tap(x, y) }
    }
    #[cfg(feature = "test-input")]
    pub fn inject_hover(&self, x: i32, y: i32) {
        unsafe { bg_inject_hover(x, y) }
    }
    #[cfg(feature = "test-input")]
    pub fn inject_swipe_right(&self) {
        unsafe { bg_inject_event(3, 19, 0) }
    }
    #[cfg(feature = "test-input")]
    pub fn test_transition_rgb(&self, incoming: bool, x: i32, y: i32) -> Result<[u8; 3], String> {
        self.test_pixel(incoming.into(), x, y)
    }
    #[cfg(feature = "test-input")]
    pub fn test_output_rgb(&self, x: i32, y: i32) -> Result<[u8; 3], String> {
        self.test_pixel(-1, x, y)
    }
    #[cfg(feature = "test-input")]
    fn test_pixel(&self, target: i32, x: i32, y: i32) -> Result<[u8; 3], String> {
        let mut rgb = [0; 3];
        if unsafe { bg_test_transition_rgb(target, x, y, rgb.as_mut_ptr()) } == 0 {
            Ok(rgb)
        } else {
            Err("Could not sample SDL transition target".into())
        }
    }
    pub(crate) fn diagnostic() -> Result<Self, String> {
        if unsafe { bg_init_diagnostic() } == 0 {
            Ok(Self {
                diagnostic: true,
                #[cfg(feature = "native-assets")]
                paint_record: Default::default(),
                #[cfg(feature = "native-assets")]
                paint_filter: std::cell::Cell::new((None, (255, 255, 255))),
                _pack_owner: None,
            })
        } else {
            Err(error())
        }
    }
    pub fn new(root: &str) -> Result<Self, String> {
        let data = crate::pak::Data::open(std::path::Path::new(root)).map_err(|e| e.to_string())?;
        Self::with_data(root, &data)
    }
    pub(crate) fn with_data(root: &str, data: &crate::pak::Data) -> Result<Self, String> {
        let owner = data.packed().then(|| Box::new(data.clone()));
        if let Some(owner) = &owner {
            let (path, size) = owner.media_pack().unwrap();
            if unsafe {
                bg_pack_open(
                    c(path.to_str().ok_or("Non UTF8 PAK path")?).as_ptr(),
                    std::ptr::from_ref(owner.as_ref()).cast(),
                    size,
                )
            } != 0
            {
                return Err("Cannot open Tsukihime-classic.pak for audio or graphics".into());
            }
        }
        if unsafe { bg_init(c(root).as_ptr(), i32::from(data.packed())) } != 0 {
            unsafe { bg_pack_close() };
            Err(error())
        } else {
            let icons = include_bytes!("../../platform/ui/buttons.png");
            unsafe { bg_button_atlas(icons.as_ptr(), icons.len() as c_int) };
            Ok(Self {
                diagnostic: false,
                #[cfg(feature = "native-assets")]
                paint_record: Default::default(),
                #[cfg(feature = "native-assets")]
                paint_filter: std::cell::Cell::new((None, (255, 255, 255))),
                _pack_owner: owner,
            })
        }
    }
    pub(crate) fn button_icon(&self, icon: i32, cx: i32, y: i32) -> bool {
        let ok = unsafe { bg_button_icon(icon, cx, y) != 0 };
        #[cfg(feature = "native-assets")]
        if ok {
            self.record_paint(|| crate::native_assets::PaintOp::Button(icon, cx, y));
        }
        ok
    }
    pub fn clear(&self, color: (i32, i32, i32)) {
        #[cfg(feature = "native-assets")]
        self.record_paint(|| crate::native_assets::PaintOp::Clear(color));
        unsafe { bg_clear(color.0, color.1, color.2) }
    }
    pub fn rect(&self, x: i32, y: i32, w: i32, h: i32, color: (i32, i32, i32, i32)) {
        #[cfg(feature = "native-assets")]
        self.record_paint(|| {
            crate::native_assets::PaintOp::Rect(crate::ui::Rect { x, y, w, h }, color)
        });
        unsafe { bg_rect(x, y, w, h, color.0, color.1, color.2, color.3) }
    }
    pub(crate) fn wait_cursor(&self, bounds: crate::ui::Rect, frame: i32, turning: bool) -> bool {
        let ok = unsafe {
            bg_wait_cursor(
                bounds.x,
                bounds.y,
                bounds.w,
                bounds.h,
                frame,
                turning.into(),
            ) != 0
        };
        #[cfg(feature = "native-assets")]
        if ok {
            self.record_paint(|| crate::native_assets::PaintOp::Cursor(bounds, frame, turning));
        }
        ok
    }
    pub(crate) fn reading_veil(&self, alpha: i32) {
        #[cfg(feature = "native-assets")]
        self.record_paint(|| crate::native_assets::PaintOp::Veil(alpha));
        unsafe { bg_reading_veil(alpha) }
    }
    pub fn line(&self, x: i32, y: i32, w: i32, color: (i32, i32, i32, i32)) {
        #[cfg(feature = "native-assets")]
        self.record_paint(|| crate::native_assets::PaintOp::Line(x, y, w, color));
        unsafe { bg_line(x, y, w, color.0, color.1, color.2, color.3) }
    }
    pub fn text(&self, text: &str, x: i32, y: i32, size: i32, face: i32, color: (i32, i32, i32)) {
        #[cfg(feature = "native-assets")]
        self.record_paint(|| crate::native_assets::PaintOp::Text {
            text: text.into(),
            x,
            y,
            size,
            face,
            color,
        });
        unsafe {
            bg_text(
                c(text).as_ptr(),
                x,
                y,
                size,
                self.ui_face(face),
                color.0,
                color.1,
                color.2,
            )
        }
    }
    pub(crate) fn title_highlight(&self, text: &str, x: i32, y: i32, size: i32, face: i32) {
        #[cfg(feature = "native-assets")]
        self.record_paint(|| crate::native_assets::PaintOp::Title {
            text: text.into(),
            x,
            y,
            size,
            face,
        });
        unsafe { bg_title_text(c(text).as_ptr(), x, y, size, self.ui_face(face)) }
    }
    /// Baseline offset needed to center the visible glyphs rather than the font's em box.
    pub(crate) fn text_midline(&self, text: &str, size: i32, face: i32) -> i32 {
        let value = unsafe { bg_text_midline(c(text).as_ptr(), size, self.ui_face(face)) };
        #[cfg(feature = "native-assets")]
        self.record_paint(|| crate::native_assets::PaintOp::Midline {
            text: text.into(),
            size,
            face,
            value,
        });
        value
    }
    pub(crate) fn baseline_text(
        &self,
        text: &str,
        (x, baseline): (i32, i32),
        (size, face): (i32, i32),
        (r, g, b): (i32, i32, i32),
    ) {
        #[cfg(feature = "native-assets")]
        self.record_paint(|| crate::native_assets::PaintOp::Baseline {
            text: text.into(),
            pos: (x, baseline),
            font: (size, face),
            color: (r, g, b),
        });
        unsafe {
            bg_baseline_text(
                c(text).as_ptr(),
                x,
                baseline,
                size,
                self.ui_face(face),
                r,
                g,
                b,
            )
        }
    }
    pub fn has_font(&self, face: i32) -> bool {
        unsafe { bg_has_font(face) != 0 }
    }
    pub(crate) fn story_glyph(
        &self,
        glyph: &str,
        pos: (i32, i32),
        font: (i32, i32),
        color: (i32, i32, i32),
        outline: i32,
        alpha: i32,
    ) {
        #[cfg(feature = "native-assets")]
        self.record_paint(|| crate::native_assets::PaintOp::Story {
            text: glyph.into(),
            pos,
            font,
            color,
            outline,
            alpha,
        });
        // At most four UTF-8 bytes for a single scalar; avoid per-glyph CString allocation.
        let mut bytes = [0u8; 5];
        bytes[..glyph.len()].copy_from_slice(glyph.as_bytes());
        unsafe {
            bg_story_glyph(
                bytes.as_ptr().cast(),
                pos.0,
                pos.1,
                font.0,
                font.1,
                color.0,
                color.1,
                color.2,
                outline,
                alpha,
            )
        }
    }
    fn ui_face(&self, face: i32) -> i32 {
        match face {
            0 | 1 if self.has_font(4) => 4, // all in-game UI, including page headings
            0 | 1 if self.has_font(5) => 5,
            0 | 1 => 0,
            7 if !self.has_font(7) && self.has_font(6) => 6,
            7 if !self.has_font(7) => 1,
            _ => face,
        }
    }
    pub fn width(&self, text: &str, size: i32, face: i32) -> i32 {
        let value = unsafe { bg_ui_measure(c(text).as_ptr(), size, self.ui_face(face)) };
        #[cfg(feature = "native-assets")]
        self.record_paint(|| crate::native_assets::PaintOp::Width {
            text: text.into(),
            size,
            face,
            story: false,
            value,
        });
        value
    }
    pub(crate) fn story_width(&self, glyph: char, size: i32, face: i32) -> i32 {
        let mut bytes = [0u8; 5];
        glyph.encode_utf8(&mut bytes);
        let value = unsafe { bg_measure(bytes.as_ptr().cast(), size, face) };
        #[cfg(feature = "native-assets")]
        self.record_paint(|| crate::native_assets::PaintOp::Width {
            text: glyph.to_string(),
            size,
            face,
            story: true,
            value,
        });
        value
    }
    // This mirrors a small C ABI; keep rectangle coordinates explicit at the boundary.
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
        let (png, len) = crate::sky::png(path).map_or((std::ptr::null(), 0), |data| {
            (data.as_ptr(), data.len() as c_int)
        });
        if unsafe { bg_image(png, len, c(path).as_ptr(), x, y, w, h, alpha, mode) } != 0 {
            let error = error();
            #[cfg(feature = "native-assets")]
            self.record_paint_error(error.clone());
            Err(error)
        } else {
            #[cfg(feature = "native-assets")]
            self.record_paint(|| crate::native_assets::PaintOp::Image {
                path: path.into(),
                rect: crate::ui::Rect { x, y, w, h },
                alpha,
                mode,
            });
            Ok(())
        }
    }
    pub(crate) fn stage_image(
        &self,
        path: &str,
        (x, y, w, h): (i32, i32, i32, i32),
        mode: i32,
    ) -> Result<i32, String> {
        let luma = unsafe { bg_stage_image(c(path).as_ptr(), x, y, w, h, mode) };
        if luma < 0 {
            let error = error();
            #[cfg(feature = "native-assets")]
            self.record_paint_error(error.clone());
            Err(error)
        } else {
            #[cfg(feature = "native-assets")]
            self.record_paint(|| crate::native_assets::PaintOp::Stage {
                path: path.into(),
                rect: crate::ui::Rect { x, y, w, h },
                mode,
                luma,
            });
            Ok(luma)
        }
    }
    pub fn pace_frame(&self) {
        unsafe {
            bg_frame_pace();
        }
    }
    pub fn present(&self) {
        #[cfg(feature = "native-assets")]
        self.record_paint(|| crate::native_assets::PaintOp::Present);
        unsafe { bg_present() }
    }
    pub fn delay(&self, ms: i32) {
        unsafe { bg_delay(ms) }
    }
    pub fn ticks(&self) -> u32 {
        unsafe { bg_ticks() }
    }
    pub fn poll(&self) -> (i32, i32, i32) {
        self.poll_with_title_hover(false)
    }
    pub(crate) fn slot_direction_held(&self) -> bool {
        unsafe { bg_slot_direction_held() != 0 }
    }
    pub(crate) fn poll_with_title_hover(&self, enabled: bool) -> (i32, i32, i32) {
        let (mut x, mut y) = (0, 0);
        let code = unsafe { bg_poll(&mut x, &mut y, enabled.into()) };
        (code, x, y)
    }
    pub fn screenshot(&self, path: &str) -> Result<(), String> {
        if unsafe { bg_screenshot(c(path).as_ptr()) } != 0 {
            Err(error())
        } else {
            Ok(())
        }
    }
    pub fn music(&self, path: &str, fade_ms: i32) -> Result<(), String> {
        if unsafe { bg_music(c(path).as_ptr(), fade_ms) } != 0 {
            Err(error())
        } else {
            Ok(())
        }
    }
    pub fn ambient(&self, path: &str) -> Result<(), String> {
        if unsafe { bg_ambient(c(path).as_ptr()) } != 0 {
            Err(error())
        } else {
            Ok(())
        }
    }
    pub fn effect(&self, path: &str) -> Result<(), String> {
        if unsafe { bg_effect(c(path).as_ptr()) } != 0 {
            Err(error())
        } else {
            Ok(())
        }
    }
    pub fn audio(&self, code: i32, value: f64) {
        unsafe { bg_audio_control(code, value) }
    }
    pub fn title_movie(&self, kind: i32) -> bool {
        let playing = unsafe { bg_title_movie(kind) != 0 };
        #[cfg(feature = "native-assets")]
        if playing {
            self.record_paint(|| crate::native_assets::PaintOp::Unsupported("live AvPlayer frame"));
        }
        playing
    }
    pub fn stop_title_movie(&self) {
        unsafe { bg_title_movie_stop() }
    }
    pub fn audio_focus(&self, resume: bool) {
        unsafe { bg_audio_focus(resume as i32) }
    }
    pub fn music_path(&self) -> Option<String> {
        let path = unsafe { CStr::from_ptr(bg_music_path()) }
            .to_string_lossy()
            .into_owned();
        (!path.is_empty()).then_some(path)
    }
    pub fn music_paused(&self) -> bool {
        unsafe { bg_music_paused() != 0 }
    }
    pub fn ambient_paused(&self) -> bool {
        unsafe { bg_ambient_paused() != 0 }
    }
    pub fn pause_ambient(&self, pause: bool) {
        unsafe { bg_pause_ambient(pause.into()) }
    }
    pub fn music_active(&self) -> bool {
        unsafe { bg_music_active() != 0 }
    }
    pub fn music_duration(&self) -> Option<f64> {
        let seconds = unsafe { bg_music_duration() };
        (seconds.is_finite() && seconds > 0.0).then_some(seconds)
    }
    pub(crate) fn record(&self, x: i32, y: i32, r: i32) {
        #[cfg(feature = "native-assets")]
        self.record_paint(|| crate::native_assets::PaintOp::Record(x, y, r));
        unsafe { bg_record(x, y, r) }
    }
    pub fn music_position(&self) -> f64 {
        unsafe { bg_music_position() }
    }

    pub fn ambient_position(&self) -> f64 {
        unsafe { bg_ambient_position() }
    }
    pub fn ambient_fade(&self, path: &str, fade_ms: u32) -> Result<(), String> {
        if unsafe { bg_ambient_fade(c(path).as_ptr(), fade_ms as i32) } != 0 {
            Err(error())
        } else {
            Ok(())
        }
    }
    pub fn seek_music(&self, position: f64) -> Result<(), String> {
        if unsafe { bg_music_seek(position) } != 0 {
            Err(error())
        } else {
            Ok(())
        }
    }
    pub(crate) fn ambient_active(&self) -> bool {
        unsafe { bg_ambient_active() != 0 }
    }
    pub(crate) fn seek_ambient(&self, position: f64) -> Result<(), String> {
        if unsafe { bg_ambient_seek(position) } != 0 {
            Err(error())
        } else {
            Ok(())
        }
    }
    pub fn restore_loops(
        &self,
        music: &str,
        ambient: &str,
        music_pos: Option<f64>,
        ambient_pos: Option<f64>,
    ) -> Result<(), String> {
        if unsafe {
            bg_restore_loops(
                c(music).as_ptr(),
                c(ambient).as_ptr(),
                music_pos.unwrap_or(-1.0),
                ambient_pos.unwrap_or(-1.0),
            )
        } != 0
        {
            Err(error())
        } else {
            Ok(())
        }
    }
    #[cfg(feature = "test-input")]
    pub fn test_fading(&self) -> (i32, i32) {
        unsafe { (bg_test_music_fading(), bg_test_ambient_fading()) }
    }
    #[cfg(feature = "test-input")]
    pub fn test_halt_channel(&self, channel: i32) {
        unsafe { bg_test_halt_channel(channel) }
    }
    #[cfg(feature = "test-input")]
    pub fn test_ambient_prefix(&self) -> u32 {
        unsafe { bg_test_ambient_prefix() }
    }
    #[cfg(feature = "test-input")]
    pub fn test_mixer_volumes(&self) -> (i32, [i32; 5]) {
        unsafe {
            (
                bg_test_music_volume(),
                [0, 1, 2, 3, 4].map(|channel| bg_test_channel_volume(channel)),
            )
        }
    }
    #[cfg(feature = "test-input")]
    pub fn test_music_paused(&self) -> bool {
        unsafe { bg_test_music_paused() != 0 }
    }
    pub fn filter(&self, mono: Option<(i32, i32, i32)>, ambient: (i32, i32, i32)) {
        #[cfg(feature = "native-assets")]
        {
            self.paint_filter.set((mono, ambient));
            self.record_paint(|| crate::native_assets::PaintOp::Filter(mono, ambient));
        }
        let (r, g, b) = mono.unwrap_or((-1, 255, 255));
        unsafe { bg_filter(r, g, b, ambient.0, ambient.1, ambient.2) }
    }
    pub fn clip(&self, enabled: bool, x: i32, y: i32, w: i32, h: i32) {
        #[cfg(feature = "native-assets")]
        self.record_paint(|| {
            crate::native_assets::PaintOp::Clip(enabled.then_some(crate::ui::Rect { x, y, w, h }))
        });
        unsafe { bg_stage_clip(enabled as i32, x, y, w, h) }
    }
    pub fn shake(&self, x: i32, y: i32) {
        #[cfg(feature = "native-assets")]
        self.record_paint(|| crate::native_assets::PaintOp::Shake(x, y));
        unsafe { bg_shake_frame(x, y) }
    }
    pub fn transition_begin(&self) -> Result<(), String> {
        #[cfg(feature = "native-assets")]
        self.record_paint(|| crate::native_assets::PaintOp::TransitionBegin);
        if unsafe { bg_transition_begin() } != 0 {
            Err(error())
        } else {
            Ok(())
        }
    }
    pub fn transition_new(&self) {
        #[cfg(feature = "native-assets")]
        self.record_paint(|| crate::native_assets::PaintOp::TransitionNew);
        unsafe { bg_transition_new() }
    }
    pub fn transition_frame(&self, p: f64) {
        #[cfg(feature = "native-assets")]
        self.record_paint(|| crate::native_assets::PaintOp::TransitionDissolve(p));
        unsafe { bg_transition_frame(p) }
    }
    pub(crate) fn transition_scroll_frame(
        &self,
        offset: (i32, i32),
        pillars_alpha: Option<u8>,
        full_master: (bool, bool),
    ) {
        #[cfg(feature = "native-assets")]
        self.record_paint(|| crate::native_assets::PaintOp::TransitionScroll {
            offset,
            pillars: pillars_alpha,
            full: full_master,
        });
        unsafe {
            bg_transition_scroll_frame(
                offset.0,
                offset.1,
                pillars_alpha.map_or(-1, i32::from),
                full_master.0.into(),
                full_master.1.into(),
            );
        }
    }
    pub(crate) fn transition_mask_frame(
        &self,
        horizontal: bool,
        pillars_alpha: Option<u8>,
        coverage: &[u8; 960],
    ) {
        #[cfg(feature = "native-assets")]
        self.record_paint(|| crate::native_assets::PaintOp::TransitionMask {
            horizontal,
            pillars: pillars_alpha,
            coverage: Box::new(*coverage),
        });
        unsafe {
            bg_transition_mask_frame(
                horizontal.into(),
                pillars_alpha.map_or(-1, i32::from),
                coverage.as_ptr(),
            );
        }
    }
    pub fn transition_end(&self) {
        #[cfg(feature = "native-assets")]
        self.record_paint(|| crate::native_assets::PaintOp::TransitionEnd);
        unsafe { bg_transition_end() }
    }
    pub fn image_size(&self, path: &str) -> Result<(i32, i32), String> {
        let (mut w, mut h) = (0, 0);
        if unsafe { bg_image_size(c(path).as_ptr(), &mut w, &mut h) } != 0 {
            Err(error())
        } else {
            Ok((w, h))
        }
    }
    pub fn stats(&self) -> (usize, usize) {
        let (mut images, mut text) = (0, 0);
        unsafe { bg_stats(&mut images, &mut text) };
        (images, text)
    }
}
impl Drop for Media {
    fn drop(&mut self) {
        unsafe {
            if self.diagnostic {
                bg_quit_diagnostic()
            } else {
                bg_quit()
            }
        }
    }
}
