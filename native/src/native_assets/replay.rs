//! Submit a captured REAL App frame to native services. The app runs once;
//! Painter may replay this immutable bounded tape for atlas recycling only.
use super::{
    ImageStats, ImageUpload, PaintOp, PaintTape, Painter, SceneDevice, TextCacheStats,
    TextureUpload, UiCanvas,
};
use crate::render2d::Color;
pub struct UiReplay<T: TextureUpload, I: ImageUpload, R: SceneDevice> {
    painter: Painter<T, I>,
    canvas: UiCanvas<R>,
    device: R,
    scenes: super::Scenes<R>,
}
#[derive(Clone, Copy, Debug)]
pub struct ReplayStats {
    pub operations: usize,
    pub text: TextCacheStats,
    pub images: ImageStats,
}
impl<T: TextureUpload, I: ImageUpload, R: SceneDevice + Clone> UiReplay<T, I, R> {
    pub fn new(painter: Painter<T, I>, device: R) -> Self {
        Self {
            painter,
            canvas: UiCanvas::new(device.clone()),
            scenes: super::Scenes::new(device.clone()),
            device,
        }
    }
    pub fn invalidate_thumbnails(&mut self) {
        self.painter.invalidate_thumbnails();
    }
    pub fn render(&mut self, tape: &PaintTape) -> Result<ReplayStats, String> {
        tape.validate()?;
        self.scenes.release();
        let mut begin = None;
        let mut end = None;
        let mut drawing = false;
        for op in tape.operations() {
            match op {
                PaintOp::UiBegin { changed, modal } => {
                    if begin.is_some() || drawing {
                        return Err("Multiple or misplaced UI capture boundaries".into());
                    }
                    begin = Some((*changed, *modal));
                }
                PaintOp::UiEnd { frame, artwork } => {
                    if begin.is_none() || end.is_some() {
                        return Err("Unmatched UI end boundary".into());
                    }
                    end = Some((*frame, artwork));
                }
                PaintOp::Filter(..) | PaintOp::Width { .. } | PaintOp::Midline { .. } => {}
                _ => {
                    if end.is_some() {
                        return Err(
                            "Paint after UI completion requires another submission boundary".into(),
                        );
                    }
                    drawing = true;
                }
            }
        }
        if begin.is_some() != end.is_some() {
            return Err("Incomplete UI paint capture".into());
        }
        let mut artwork = None;
        let ready = self.painter.encode_frame(960, 544, |p| {
            for op in tape.operations() {
                op.apply(p)?;
            }
            artwork = if let Some((_, Some((path, bounds)))) = end {
                Some((p.image_view(path)?, *bounds))
            } else {
                None
            };
            Ok(())
        })?;
        if let Some((changed, modal)) = begin {
            self.canvas.capture(changed, modal, ready.commands())?;
            self.canvas.end(end.unwrap().0, artwork)?;
        } else {
            self.device
                .draw(ready.commands(), None, Color::rgba(6, 22, 76, 255))?;
        }
        Ok(ReplayStats {
            operations: tape.operations().len(),
            text: ready.text(),
            images: ready.images(),
        })
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SequenceStats {
    pub captures: usize,
    pub frames: usize,
    pub presents: usize,
}
impl<T: TextureUpload, I: ImageUpload, R: super::PresentDevice + Clone> UiReplay<T, I, R> {
    /// Replay recorded samples, never input/VM/audio. Presents are explicit;
    /// timing/pace belongs to the platform run loop, not this verifier.
    pub fn render_sequence(&mut self, tape: &PaintTape) -> Result<SequenceStats, String> {
        tape.validate()?;
        validate_sequence(tape)?;
        self.canvas.release();
        self.scenes.release();
        let mut target = None;
        let mut first = 0;
        let mut stats = SequenceStats::default();
        let mut screen_ready = false;
        for (index, op) in tape.operations().iter().enumerate() {
            let boundary = matches!(
                op,
                PaintOp::TransitionBegin
                    | PaintOp::TransitionNew
                    | PaintOp::TransitionDissolve(_)
                    | PaintOp::TransitionScroll { .. }
                    | PaintOp::TransitionMask { .. }
                    | PaintOp::TransitionEnd
                    | PaintOp::Shake(..)
                    | PaintOp::Present
            );
            if !boundary {
                continue;
            }
            if index > first {
                let operations = &tape.operations()[first..index];
                let ready = self.painter.encode_frame(960, 544, |p| {
                    for op in operations {
                        op.apply(p)?;
                    }
                    Ok(())
                })?;
                let drawing = operations.iter().any(|op| {
                    !matches!(
                        op,
                        PaintOp::Filter(..) | PaintOp::Width { .. } | PaintOp::Midline { .. }
                    )
                });
                if let Some(slot) = target.filter(|_| drawing) {
                    self.scenes
                        .capture(slot, ready.commands(), Color::rgba(0, 0, 0, 255))?;
                    stats.captures += 1;
                } else if target.is_none() && drawing {
                    self.device
                        .draw(ready.commands(), None, Color::rgba(0, 0, 0, 255))?;
                    screen_ready = true;
                }
            }
            match op {
                PaintOp::TransitionBegin => {
                    if target.is_some() {
                        return Err("Nested story target capture".into());
                    }
                    target = Some(super::SceneSlot::Old);
                    screen_ready = false;
                }
                PaintOp::TransitionNew => {
                    if !matches!(target, Some(super::SceneSlot::Old)) {
                        return Err("Incoming story capture without outgoing target".into());
                    }
                    target = Some(super::SceneSlot::New);
                }
                PaintOp::TransitionDissolve(progress) => {
                    if !matches!(target, Some(super::SceneSlot::New)) {
                        return Err("Dissolve outside story transition".into());
                    }
                    self.scenes.dissolve(*progress)?;
                    stats.frames += 1;
                    screen_ready = true;
                }
                PaintOp::TransitionScroll {
                    offset,
                    pillars,
                    full,
                } => {
                    if !matches!(target, Some(super::SceneSlot::New)) {
                        return Err("Scroll outside story transition".into());
                    }
                    self.scenes.scroll(*offset, *pillars, *full)?;
                    stats.frames += 1;
                    screen_ready = true;
                }
                PaintOp::TransitionMask {
                    horizontal,
                    pillars,
                    coverage,
                } => {
                    if !matches!(target, Some(super::SceneSlot::New)) {
                        return Err("Mask outside story transition".into());
                    }
                    self.scenes.mask(*horizontal, *pillars, coverage)?;
                    stats.frames += 1;
                    screen_ready = true;
                }
                PaintOp::Shake(x, y) => {
                    self.scenes.shake(*x, *y)?;
                    stats.frames += 1;
                    screen_ready = true;
                }
                PaintOp::Present => {
                    if !screen_ready {
                        return Err("Present without completed native frame".into());
                    }
                    self.device.present()?;
                    stats.presents += 1;
                    screen_ready = false;
                }
                PaintOp::TransitionEnd => {
                    if target.is_none() {
                        return Err("Story transition end without begin".into());
                    }
                    target = None;
                    self.scenes.release();
                }
                _ => unreachable!(),
            }
            first = index + 1;
        }
        if first != tape.operations().len() || target.is_some() {
            return Err("Unsubmitted/incomplete paint sequence".into());
        }
        Ok(stats)
    }
}

fn validate_sequence(tape: &PaintTape) -> Result<(), String> {
    if !matches!(
        tape.operations().last(),
        Some(PaintOp::Present | PaintOp::TransitionEnd)
    ) {
        return Err("Unconsumed paint suffix requires a submission boundary".into());
    }

    let mut target = 0;
    let mut pending = false;
    let mut incoming = false;
    let mut ready = false;
    for op in tape.operations() {
        match op {
            PaintOp::UiBegin { .. } | PaintOp::UiEnd { .. } => {
                return Err("UI snapshot boundaries are not a story sequence".into())
            }
            PaintOp::Unsupported(name) => return Err(format!("Unsupported captured draw {name}")),
            PaintOp::TransitionBegin => {
                if target != 0 || pending {
                    return Err("Nested/unflushed story capture".into());
                }
                target = 1;
                incoming = false;
                ready = false;
            }
            PaintOp::TransitionNew => {
                if target != 1 || !pending {
                    return Err("Missing outgoing story pixels".into());
                }
                target = 2;
                pending = false;
            }
            PaintOp::TransitionDissolve(p) => {
                if !p.is_finite() {
                    return Err("Non-finite dissolve progress".into());
                }
                if target != 2 || (!pending && !incoming) {
                    return Err("Missing incoming story pixels".into());
                }
                incoming = true;
                pending = false;
                ready = true;
            }
            PaintOp::TransitionScroll { offset, .. } => {
                if !(-960..=960).contains(&offset.0) || !(-544..=544).contains(&offset.1) {
                    return Err("Scroll outside master extent".into());
                }
                if target != 2 || (!pending && !incoming) {
                    return Err("Missing incoming story pixels".into());
                }
                incoming = true;
                pending = false;
                ready = true;
            }
            PaintOp::TransitionMask { .. } | PaintOp::Shake(..) => {
                if target != 2 || (!pending && !incoming) {
                    return Err("Missing incoming story pixels".into());
                }
                incoming = true;
                pending = false;
                ready = true;
            }
            PaintOp::Present => {
                if target == 0 && pending {
                    pending = false;
                    ready = true;
                }
                if !ready {
                    return Err("Present without completed frame".into());
                }
                ready = false;
            }
            PaintOp::TransitionEnd => {
                if target != 2 {
                    return Err("Unmatched story end".into());
                }
                target = 0;
                incoming = false;
                pending = false;
            }
            PaintOp::Filter(..) | PaintOp::Width { .. } | PaintOp::Midline { .. } => {}
            _ => pending = true,
        }
    }
    if target != 0 || pending {
        return Err("Incomplete story paint sequence".into());
    }
    Ok(())
}

/// Fully owned native draw backend. Construction has no self-referential
/// lifetimes: textures and services hold shared UI-thread context leases.
#[cfg(all(target_os = "vita", feature = "native-gxm"))]
pub type NativeReplay = UiReplay<super::GxmUpload, super::GxmUpload, super::GxmUpload>;
#[cfg(all(target_os = "vita", feature = "native-gxm"))]
impl NativeReplay {
    /// Caller chooses an explicit save/screenshot path and atomic publication;
    /// this readback/encode operation never opens a file by itself.
    pub fn screenshot_png(&self) -> Result<Vec<u8>, String> {
        let ((width, height), rgba) = self.device.0.read_rgba(None)?;
        super::Png {
            width,
            height,
            rgba,
        }
        .encode()
    }
    pub fn open_gxm(
        data: crate::pak::Data,
        project: Option<&std::path::Path>,
        saves: Option<&std::path::Path>,
    ) -> Result<Self, String> {
        let device = crate::native_gxm::Device::open()?;
        let upload = super::GxmUpload(device);
        // 3 UI color+depth targets ~12MiB, glyph RGBA <=4MiB, image pool12MiB.
        // Remains below device's32MiB shared target/texture budget; driver remains
        // the hard authority. UI/scene targets are released when switching modes.
        let text = super::TextCache::new(upload.clone(), 512, 4)?;
        let images = super::ImageCache::new(data.clone(), upload.clone(), 12 * 1024 * 1024)?
            .with_auxiliary_roots(project, saves)?;
        Ok(Self::new(
            super::Painter::new(super::Fonts::new(data), text, images),
            upload,
        ))
    }
}

/// Streaming submission boundaries used by actual native Media. Unlike a captured
/// whole transition, these calls retain offscreen snapshots across game frames.
#[derive(Clone, Debug)]
pub enum Submission {
    Frame,
    Overlay,
    Old,
    New,
    Dissolve(f64),
    Scroll((i32, i32), Option<u8>, (bool, bool)),
    Mask(bool, Option<u8>, Box<[u8; 960]>),
    Shake(i32, i32),
    Present,
    End,
}
pub struct LiveReplay<T: TextureUpload, I: ImageUpload, R: super::PresentDevice> {
    replay: UiReplay<T, I, R>,
    old: bool,
    incoming: bool,
    ready: bool,
    video: Option<R::Target>,
}
impl<T: TextureUpload, I: ImageUpload, R: super::PresentDevice + Clone> LiveReplay<T, I, R> {
    pub fn new(painter: Painter<T, I>, device: R) -> Self {
        Self::from_replay(UiReplay::new(painter, device))
    }
    pub fn from_replay(replay: UiReplay<T, I, R>) -> Self {
        Self {
            replay,
            old: false,
            incoming: false,
            ready: false,
            video: None,
        }
    }
    pub fn submit(&mut self, tape: &PaintTape, boundary: Submission) -> Result<(), String> {
        tape.validate()?;
        let empty = tape.operations().is_empty();
        match &boundary {
            Submission::Old if self.old || empty => {
                return Err("Invalid outgoing native snapshot".into())
            }
            Submission::New if !self.old || self.incoming || empty => {
                return Err("Invalid incoming native snapshot".into())
            }
            Submission::Dissolve(p) if !self.incoming || !p.is_finite() => {
                return Err("Invalid native dissolve".into())
            }
            Submission::Scroll((x, y), _, _)
                if !self.incoming || !(-960..=960).contains(x) || !(-544..=544).contains(y) =>
            {
                return Err("Invalid native scroll".into())
            }
            Submission::Mask(..) | Submission::Shake(..) if !self.incoming => {
                return Err("Missing native transition snapshots".into())
            }
            Submission::Overlay if !self.ready || !self.incoming => {
                return Err("Native overlay requires a composed transition frame".into())
            }
            Submission::Present if !self.ready || !empty => {
                return Err("Present requires a completed native frame and no pending paint".into())
            }
            Submission::End if !self.old || !empty => {
                return Err("Invalid native transition end".into())
            }
            Submission::Frame if self.old => {
                return Err("Normal paint during native transition".into())
            }
            _ => (),
        }
        let capture = match boundary {
            Submission::Old => Some(super::SceneSlot::Old),
            Submission::New => Some(super::SceneSlot::New),
            _ => None,
        };
        if let Some(slot) = capture {
            // Do not clear targets or submit pixels on an illegal tape.
            for op in tape.operations() {
                if matches!(
                    op,
                    PaintOp::UiBegin { .. }
                        | PaintOp::UiEnd { .. }
                        | PaintOp::Present
                        | PaintOp::TransitionBegin
                        | PaintOp::TransitionNew
                        | PaintOp::TransitionDissolve(_)
                        | PaintOp::TransitionScroll { .. }
                        | PaintOp::TransitionMask { .. }
                        | PaintOp::TransitionEnd
                        | PaintOp::Shake(..)
                        | PaintOp::Unsupported(_)
                ) {
                    return Err("Invalid control command inside native snapshot".into());
                }
            }
            self.replay.canvas.release();
            let frame = self.replay.painter.encode_frame(960, 544, |p| {
                for op in tape.operations() {
                    op.apply(p)?;
                }
                Ok(())
            })?;
            self.replay
                .scenes
                .capture(slot, frame.commands(), Color::rgba(6, 22, 76, 255))?;
            self.old = true;
            self.incoming = matches!(slot, super::SceneSlot::New);
            self.ready = false;
            return Ok(());
        }
        if !matches!(boundary, Submission::Frame | Submission::Overlay) && !empty {
            return Err("Composition boundary has pending native paint".into());
        }
        match boundary {
            Submission::Frame => {
                self.replay.render(tape)?;
                self.ready = true;
            }
            Submission::Overlay => {
                for op in tape.operations() {
                    if matches!(
                        op,
                        PaintOp::UiBegin { .. }
                            | PaintOp::UiEnd { .. }
                            | PaintOp::Present
                            | PaintOp::TransitionBegin
                            | PaintOp::TransitionNew
                            | PaintOp::TransitionDissolve(_)
                            | PaintOp::TransitionScroll { .. }
                            | PaintOp::TransitionMask { .. }
                            | PaintOp::TransitionEnd
                            | PaintOp::Shake(..)
                            | PaintOp::Unsupported(_)
                    ) {
                        return Err("Invalid control operation in native overlay".into());
                    }
                }
                let frame = self.replay.painter.encode_frame(960, 544, |p| {
                    for op in tape.operations() {
                        op.apply(p)?;
                    }
                    Ok(())
                })?;
                self.replay.scenes.overlay(frame.commands())?;
            }
            Submission::Dissolve(p) => {
                self.replay.scenes.dissolve(p)?;
                self.ready = true;
            }
            Submission::Scroll(offset, pillars, full) => {
                self.replay.scenes.scroll(offset, pillars, full)?;
                self.ready = true;
            }
            Submission::Mask(horizontal, pillars, coverage) => {
                self.replay.scenes.mask(horizontal, pillars, &coverage)?;
                self.ready = true;
            }
            Submission::Shake(x, y) => {
                self.replay.scenes.shake(x, y)?;
                self.ready = true;
            }
            Submission::Present => {
                self.replay.device.present()?;
                self.ready = false;
            }
            Submission::End => {
                self.replay.scenes.release();
                self.old = false;
                self.incoming = false;
                self.ready = false;
            }
            Submission::Old | Submission::New => unreachable!(),
        }
        Ok(())
    }
    pub fn invalidate_thumbnails(&mut self) {
        self.replay.invalidate_thumbnails();
    }
    pub fn has_font(&mut self, face: i32) -> bool {
        self.replay.painter.has_font(face)
    }
    pub fn font_info(&mut self, face: i32, text: &str) -> Result<(i32, String, String), String> {
        self.replay.painter.font_info(face, text)
    }
    pub fn measure(
        &mut self,
        text: &str,
        size: i32,
        face: i32,
        story: bool,
        midline: bool,
    ) -> Result<i32, String> {
        self.replay
            .painter
            .measure(text, size, face, story, midline)
    }

    pub fn image_info(
        &mut self,
        path: &str,
        filter: super::ImageFilter,
    ) -> Result<((i32, i32), i32), String> {
        self.replay.painter.image_info(path, filter)
    }
}

impl<T: TextureUpload, I: ImageUpload, R: super::PresentDevice + Clone> LiveReplay<T, I, R> {
    pub fn stats(&self) -> (usize, usize) {
        self.replay.painter.statistics()
    }
}

impl<T: TextureUpload, I: ImageUpload, R: super::ReadbackDevice + Clone> LiveReplay<T, I, R> {
    pub fn screenshot_png(&self) -> Result<Vec<u8>, String> {
        self.replay.device.screenshot_png()
    }
}

impl<T: TextureUpload, I: ImageUpload, R: super::PresentDevice + super::VideoDevice + Clone>
    LiveReplay<T, I, R>
{
    pub fn stage_video(&mut self, frame: &super::MappedFrame<'_>) -> Result<(), String> {
        self.replay.painter.video(None);
        if self.video.is_none() {
            self.video = Some(self.replay.device.target()?);
        }
        let target = self.video.as_ref().unwrap();
        if let Err(error) = self.replay.device.capture_video(frame, target) {
            self.video = None;
            return Err(error);
        }
        self.replay.painter.video(Some(super::ImageView {
            id: R::id(target),
            size: (960, 544),
            luma: 0,
        }));
        Ok(())
    }
    pub fn video_ready(&self) -> bool {
        self.video.is_some()
    }
    pub fn clear_video(&mut self) {
        self.replay.painter.video(None);
        self.video = None;
    }
}
