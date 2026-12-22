//! Atlas ownership and upload scheduling. The production adapter uses direct
//! GXM; host tests supply a bounded recording uploader, not a graphics driver.
use super::{Atlas, Dirty, Fonts, PlacedGlyph, TextMetrics};
use crate::render2d::{Blend, Color, Encoder, Filter, Rect, TextureId};

/// Textures stay valid until dropped. create uploads a whole square; update
/// copies a tightly packed region and must fence prior GPU readers before reuse.
/// It must not mutate other texture regions or return a white-pixel handle.
pub trait TextureUpload {
    type Texture;
    fn create(&mut self, side: u32, rgba: &[u8]) -> Result<Self::Texture, String>;
    fn update(
        &mut self,
        texture: &mut Self::Texture,
        region: Dirty,
        rgba: &[u8],
    ) -> Result<(), String>;
    fn id(texture: &Self::Texture) -> TextureId;
}
#[derive(Clone, Copy)]
pub struct TextStyle {
    pub face: u8,
    pub size: u16,
    pub tracking: i32,
    pub color: Color,
    pub outline: Option<(u8, Color)>,
}
/// Append-only within a frame; the scoped path can recycle only while discarding
/// and replaying a complete unsubmitted frame. Legacy unscoped use cannot recycle.
pub struct TextCache<U: TextureUpload> {
    atlas: Atlas,
    uploader: U,
    textures: Vec<U::Texture>,
    recycles: u64,
    scoped_used: bool,
    unscoped_used: bool,
    spare_commands: Option<Encoder>,
}
impl<U: TextureUpload> TextCache<U> {
    pub fn new(uploader: U, side: u32, pages: usize) -> Result<Self, String> {
        Ok(Self {
            atlas: Atlas::new(side, pages).map_err(|e| format!("Atlas {e:?}"))?,
            uploader,
            textures: Vec::new(),
            recycles: 0,
            scoped_used: false,
            unscoped_used: false,
            spare_commands: None,
        })
    }
    pub fn entry_count(&self) -> usize {
        self.atlas.len()
    }
    pub fn uploader(&self) -> &U {
        &self.uploader
    }
    pub fn uploader_mut(&mut self) -> &mut U {
        &mut self.uploader
    }
    /// Compose a complete frame from a read-only UI snapshot. The closure can
    /// run twice if the atlas fills: do not advance timers, input or game state
    /// here. Upload/encode failures never return a publishable half-frame.
    ///
    /// ReadyTextFrame holds the cache borrow through submission; commands must
    /// not be copied/cached beyond it. In-flight GXM reads are fenced by updates.
    pub fn encode_frame<'c>(
        &'c mut self,
        fonts: &mut Fonts,
        width: u32,
        height: u32,
        mut compose: impl FnMut(&mut TextFrame<'_, U>) -> Result<(), String>,
    ) -> Result<ReadyTextFrame<'c, U>, String> {
        if self.unscoped_used {
            return Err("Cannot recycle a cache used for unscoped commands".into());
        }
        self.scoped_used = true;
        // Retain one bounded command allocation across the possible replay.
        let mut commands = match self.spare_commands.take() {
            Some(commands) if commands.dimensions() == (width, height) => commands,
            _ => Encoder::new(width, height).map_err(|e| format!("Frame {e:?}"))?,
        };
        for attempt in 0..2 {
            if self.atlas.exhausted() {
                self.atlas.recycle();
                self.recycles = self.recycles.saturating_add(1);
            }
            commands.clear_commands();
            let mut frame = TextFrame {
                cache: self,
                fonts,
                commands: &mut commands,
                failure: None,
            };
            let result = compose(&mut frame);
            let result = frame.failure.map_or(result, Err);
            match result {
                Ok(()) => {
                    return Ok(ReadyTextFrame {
                        commands: Some(commands),
                        owner: self,
                    })
                }
                Err(_) if attempt == 0 && self.atlas.exhausted() => continue,
                Err(e) => {
                    commands.clear_commands();
                    self.spare_commands = Some(commands);
                    return Err(e);
                }
            }
        }
        unreachable!("two bounded frame attempts return or fail")
    }
    fn sync(&mut self) -> Result<(), String> {
        for (page, region) in self.atlas.missing_uploads() {
            let rgba = self
                .atlas
                .rgba_region(page, region)
                .map_err(|e| format!("Atlas {e:?}"))?;
            if page == self.textures.len() {
                // New pages are always fully dirty, including transparent padding.
                let texture = self.uploader.create(self.atlas.side(), &rgba)?;
                self.textures.push(texture);
            } else {
                self.uploader
                    .update(&mut self.textures[page], region, &rgba)?;
            }
            self.atlas
                .mark_uploaded(page)
                .map_err(|e| format!("Atlas {e:?}"))?;
        }
        Ok(())
    }
    /// Origin is (left, baseline), never the top of a font's bounding box.
    /// All glyphs/outline passes and uploads are ready before appending commands.
    pub fn draw(
        &mut self,
        fonts: &mut Fonts,
        commands: &mut Encoder,
        text: &str,
        origin: (f32, f32),
        style: TextStyle,
    ) -> Result<TextMetrics, String> {
        if self.scoped_used {
            return Err("Scoped cache requires encode_frame".into());
        }
        self.unscoped_used = true;
        self.draw_run(fonts, commands, text, origin, style)
    }
    fn draw_run(
        &mut self,
        fonts: &mut Fonts,
        commands: &mut Encoder,
        text: &str,
        origin: (f32, f32),
        style: TextStyle,
    ) -> Result<TextMetrics, String> {
        self.draw_run_mode(fonts, commands, text, origin, style, false)
    }
    #[allow(clippy::too_many_arguments)]
    fn draw_run_mode(
        &mut self,
        fonts: &mut Fonts,
        commands: &mut Encoder,
        text: &str,
        origin: (f32, f32),
        style: TextStyle,
        ui: bool,
    ) -> Result<TextMetrics, String> {
        if !origin.0.is_finite()
            || !origin.1.is_finite()
            || style.outline.is_some_and(|(n, _)| n == 0 || n > 4)
        {
            return Err("Invalid text position/outline".into());
        }
        let mut fill = if ui {
            fonts.prepare_ui(&mut self.atlas, text, style.face, style.size)?
        } else {
            fonts.prepare(
                &mut self.atlas,
                text,
                style.face,
                style.size,
                style.tracking,
            )?
        };
        let mut stroke = Vec::new();
        if let Some((width, _)) = style.outline {
            for g in &fill.glyphs {
                // Spaces must not acquire a visible .notdef border.
                if g.slot.width == 0 || g.slot.height == 0 {
                    continue;
                }
                let (_, slot) = fonts.glyph(&mut self.atlas, g.face, style.size, g.ch, width)?;
                stroke.push(PlacedGlyph { slot, ..*g });
            }
        }
        if ui {
            fill.glyphs = super::composite::caption_quads(
                &mut self.atlas,
                &fill.glyphs,
                style.face,
                style.size,
                0,
            )?;
            if let Some((width, _)) = style.outline {
                stroke = super::composite::caption_quads(
                    &mut self.atlas,
                    &stroke,
                    style.face,
                    style.size,
                    width,
                )?;
            }
        }
        let count = fill
            .glyphs
            .iter()
            .chain(stroke.iter())
            .filter(|g| g.slot.width > 0 && g.slot.height > 0)
            .count();
        if count > commands.remaining_quads() {
            return Err("Text command capacity exceeded".into());
        }
        self.sync()?;
        // After preflight, all sources/destinations are bounded by internal atlas
        // slots and at most 8192 characters; these image calls cannot partially fail.
        let mut pass = |glyphs: &[PlacedGlyph], color: Color| -> Result<(), String> {
            for g in glyphs {
                let s = g.slot;
                if s.width == 0 || s.height == 0 {
                    continue;
                }
                commands
                    .image(
                        U::id(&self.textures[s.page]),
                        (self.atlas.side(), self.atlas.side()),
                        Rect::new(s.x as f32, s.y as f32, s.width as f32, s.height as f32),
                        Rect::new(
                            origin.0 + (g.x + s.left) as f32,
                            origin.1 - s.top as f32,
                            s.width as f32,
                            s.height as f32,
                        ),
                        color,
                        Blend::Alpha,
                        Filter::Nearest,
                    )
                    .map_err(|e| format!("Text encode {e:?}"))?;
            }
            Ok(())
        };
        if let Some((_, color)) = style.outline {
            pass(&stroke, color)?;
        }
        pass(&fill.glyphs, style.color)?;
        Ok(fill.metrics)
    }
}
/// A complete encoded frame borrows the text pages until submitted or dropped.
/// The only public command view is immutable and tied to this guard's lifetime.
/// The following attempt to reuse pages while the prior frame is live is rejected:
/// ```compile_fail
/// use blueglass_native::native_assets::{TextCache, Fonts, TextureUpload};
/// fn overlapping<U: TextureUpload>(cache: &mut TextCache<U>, fonts: &mut Fonts) {
///     let ready = cache.encode_frame(fonts,960,544,|_|Ok(())).unwrap();
///     let next = cache.encode_frame(fonts,960,544,|_|Ok(()));
///     println!("{}", ready.commands().vertices().len());
/// }
/// ```
pub struct ReadyTextFrame<'c, U: TextureUpload> {
    commands: Option<Encoder>,
    owner: &'c mut TextCache<U>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextCacheStats {
    pub pages: usize,
    pub entries: usize,
    pub recycles: u64,
}
impl<U: TextureUpload> ReadyTextFrame<'_, U> {
    pub fn commands(&self) -> &Encoder {
        self.commands.as_ref().expect("live encoded frame")
    }
    pub fn statistics(&self) -> TextCacheStats {
        TextCacheStats {
            pages: self.owner.atlas.pages(),
            entries: self.owner.atlas.len(),
            recycles: self.owner.recycles,
        }
    }
}
impl<U: TextureUpload> Drop for ReadyTextFrame<'_, U> {
    fn drop(&mut self) {
        // Reuse the ~800 KiB bounded command buffers instead of allocating and
        // freeing their maximum capacity for each Vita UI frame.
        if let Some(mut commands) = self.commands.take() {
            commands.clear_commands();
            self.owner.spare_commands = Some(commands);
        }
    }
}
/// Transient composition interface. Errors are latched even if a caller ignores
/// a Result, so only complete command buffers can become ReadyTextFrame.
pub struct TextFrame<'f, U: TextureUpload> {
    cache: &'f mut TextCache<U>,
    fonts: &'f mut Fonts,
    commands: &'f mut Encoder,
    failure: Option<String>,
}
impl<U: TextureUpload> TextFrame<'_, U> {
    fn check<T>(&mut self, result: Result<T, String>) -> Result<T, String> {
        if let Err(e) = &result {
            self.failure.get_or_insert_with(|| e.clone());
        }
        result
    }
    pub fn text(
        &mut self,
        text: &str,
        origin: (f32, f32),
        style: TextStyle,
    ) -> Result<TextMetrics, String> {
        if let Some(e) = &self.failure {
            return Err(e.clone());
        }
        let result = self
            .cache
            .draw_run(self.fonts, self.commands, text, origin, style);
        self.check(result)
    }
    pub(crate) fn ui_layout(
        &mut self,
        text: &str,
        size: i32,
        face: i32,
        map_ui: bool,
    ) -> Result<(TextMetrics, u8), String> {
        if let Some(e) = &self.failure {
            return Err(e.clone());
        }
        if !(0..8).contains(&face) {
            return self.check(Err("UI font face/size out of range".into()));
        }
        let face = if map_ui {
            self.fonts.ui_face(face as u8)
        } else {
            face as u8
        };
        let result = self
            .fonts
            .measure_ui(text, face, size.clamp(8, 63) as u16)
            .map(|metrics| (metrics, face));
        self.check(result)
    }
    pub(crate) fn ui_text(
        &mut self,
        text: &str,
        origin: (f32, f32),
        style: TextStyle,
    ) -> Result<TextMetrics, String> {
        if let Some(e) = &self.failure {
            return Err(e.clone());
        }
        let result = self
            .cache
            .draw_run_mode(self.fonts, self.commands, text, origin, style, true);
        self.check(result)
    }
    pub(crate) fn checked<T>(&mut self, result: Result<T, String>) -> Result<T, String> {
        self.check(result)
    }
    pub fn geometry(
        &mut self,
        encode: impl FnOnce(&mut Encoder) -> Result<(), crate::render2d::Error>,
    ) -> Result<(), String> {
        if let Some(e) = &self.failure {
            return Err(e.clone());
        }
        let result = encode(self.commands).map_err(|e| format!("Frame geometry {e:?}"));
        self.check(result)
    }
}
#[cfg(all(target_os = "vita", feature = "native-gxm"))]
#[derive(Clone)]
pub struct GxmUpload(pub crate::native_gxm::Device);
#[cfg(all(target_os = "vita", feature = "native-gxm"))]
impl TextureUpload for GxmUpload {
    type Texture = crate::native_gxm::Texture;
    fn create(&mut self, side: u32, rgba: &[u8]) -> Result<Self::Texture, String> {
        self.0.upload_rgba(side, side, rgba)
    }
    fn update(&mut self, texture: &mut Self::Texture, r: Dirty, rgba: &[u8]) -> Result<(), String> {
        texture.update_rgba(r.x, r.y, r.width, r.height, rgba)
    }
    fn id(texture: &Self::Texture) -> TextureId {
        texture.id()
    }
}
