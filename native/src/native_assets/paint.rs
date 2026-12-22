//! Scoped owner of native text AND image residency. The future Media adapter
//! can replay one immutable game/UI snapshot through this boundary.
use super::{
    Fonts, FrameImages, ImageCache, ImageFilter, ImageStats, ImageUpload, NativeUi, ReadyTextFrame,
    TextCache, TextCacheStats, TextureUpload,
};
use crate::{render2d::Encoder, ui::Rect};
pub struct Painter<T: TextureUpload, I: ImageUpload> {
    fonts: Fonts,
    text: TextCache<T>,
    images: ImageCache<I>,
    filter: ImageFilter,
    video: Option<super::ImageView>,
}
impl<T: TextureUpload, I: ImageUpload> Painter<T, I> {
    pub fn new(fonts: Fonts, text: TextCache<T>, images: ImageCache<I>) -> Self {
        Self {
            fonts,
            text,
            images,
            filter: ImageFilter::default(),
            video: None,
        }
    }
    pub(crate) fn video(&mut self, frame: Option<super::ImageView>) {
        self.video = frame;
    }
    pub fn statistics(&self) -> (usize, usize) {
        (self.images.statistics().entries, self.text.entry_count())
    }
    pub fn has_font(&mut self, face: i32) -> bool {
        (0..8).contains(&face) && self.fonts.has_face(face as u8)
    }
    pub fn font_info(&mut self, face: i32, text: &str) -> Result<(i32, String, String), String> {
        self.fonts.describe(face, text)
    }
    pub fn image_info(
        &mut self,
        path: &str,
        filter: ImageFilter,
    ) -> Result<((i32, i32), i32), String> {
        let mut frame = self.images.frame();
        let image = frame.get(path, filter)?;
        Ok(((image.size.0 as i32, image.size.1 as i32), image.luma))
    }
    pub fn invalidate_thumbnails(&mut self) {
        self.images.invalidate_thumbnails();
    }
    pub fn measure(
        &mut self,
        text: &str,
        size: i32,
        face: i32,
        story: bool,
        midline: bool,
    ) -> Result<i32, String> {
        if !(0..8).contains(&face) {
            return Err("UI font face/size out of range".into());
        }
        if story && text.chars().count() != 1 {
            return Err("Story measurement requires one scalar".into());
        }
        let actual = if story {
            face as u8
        } else {
            self.fonts.ui_face(face as u8)
        };
        let metrics = self
            .fonts
            .measure_ui(text, actual, size.clamp(8, 63) as u16)?;
        Ok(if midline {
            if metrics.ink_top == metrics.ink_bottom {
                size / 3
            } else {
                (-metrics.ink_bottom - metrics.ink_top + 1) / 2
            }
        } else {
            metrics.width
        })
    }
    /// Encoding may be replayed once to recycle text pages. Never advance VM,
    /// input, animation clocks or audio here. Images remain pinned across replay.
    pub fn encode_frame<'c>(
        &'c mut self,
        width: u32,
        height: u32,
        mut compose: impl FnMut(&mut PaintFrame<'_, '_, '_, T, I>) -> Result<(), String>,
    ) -> Result<ReadyPaintFrame<'c, T, I>, String> {
        let mut images = self.images.frame();
        let initial = self.filter;
        let mut final_filter = initial;
        let text = self
            .text
            .encode_frame(&mut self.fonts, width, height, |frame| {
                let mut paint = PaintFrame {
                    ui: NativeUi::new(frame),
                    images: &mut images,
                    filter: initial,
                    video: self.video,
                };
                compose(&mut paint)?;
                final_filter = paint.filter;
                Ok(())
            })?;
        self.filter = final_filter;
        Ok(ReadyPaintFrame { text, images })
    }
}
/// Both image and glyph residency stay borrowed until submission/drop.
/// ```compile_fail
/// use blueglass_native::native_assets::{Painter,TextureUpload,ImageUpload};
/// fn overlapping<T:TextureUpload,I:ImageUpload>(paint:&mut Painter<T,I>){
///     let first=paint.encode_frame(960,544,|_|Ok(())).unwrap();
///     let second=paint.encode_frame(960,544,|_|Ok(()));
///     println!("{}",first.commands().vertices().len());
/// }
/// ```
pub struct ReadyPaintFrame<'c, T: TextureUpload, I: ImageUpload> {
    text: ReadyTextFrame<'c, T>,
    images: FrameImages<'c, I>,
}
impl<T: TextureUpload, I: ImageUpload> ReadyPaintFrame<'_, T, I> {
    pub fn commands(&self) -> &Encoder {
        self.text.commands()
    }
    pub fn text(&self) -> TextCacheStats {
        self.text.statistics()
    }
    pub fn images(&self) -> ImageStats {
        self.images.statistics()
    }
}
pub struct PaintFrame<'p, 'f, 'i, T: TextureUpload, I: ImageUpload> {
    ui: NativeUi<'p, 'f, T>,
    images: &'p mut FrameImages<'i, I>,
    filter: ImageFilter,
    video: Option<super::ImageView>,
}
impl<'p, 'f, 'i, T: TextureUpload, I: ImageUpload> PaintFrame<'p, 'f, 'i, T, I> {
    pub fn video_frame(&mut self) -> Result<(), String> {
        let image = self
            .video
            .ok_or("Video paint has no retained native frame")?;
        self.ui.image(
            image.id,
            image.size,
            Rect {
                x: 0,
                y: 0,
                w: 960,
                h: 544,
            },
            255,
            0,
        )
    }
    pub fn ui(&mut self) -> &mut NativeUi<'p, 'f, T> {
        &mut self.ui
    }
    pub fn filter(&mut self, filter: ImageFilter) {
        self.filter = filter;
    }
    pub fn image(&mut self, path: &str, dst: Rect, alpha: i32, mode: i32) -> Result<(), String> {
        let result = self.images.get(path, self.filter);
        let image = self.ui.resource(result)?;
        if mode == 0 && crate::sky::png(path).is_some() {
            return self.ui.image_region_filtered(
                image.id,
                image.size,
                Rect {
                    x: 0,
                    y: 0,
                    w: image.size.0 as i32,
                    h: image.size.1 as i32,
                },
                dst,
                alpha,
                crate::render2d::Filter::Linear,
            );
        }
        self.ui.image(image.id, image.size, dst, alpha, mode)
    }
    pub fn button_icon(&mut self, icon: i32, cx: i32, y: i32) -> Result<bool, String> {
        if !(0..9).contains(&icon) {
            return Ok(false);
        }
        let result = self.images.builtin(super::BuiltinImage::Buttons);
        let image = self.ui.resource(result)?;
        let x = self.ui.resource(
            cx.checked_sub(24)
                .ok_or_else(|| "Button position overflow".to_owned()),
        )?;
        self.ui.image_region(
            image.id,
            image.size,
            Rect {
                x: icon * 48,
                y: 0,
                w: 48,
                h: 24,
            },
            Rect { x, y, w: 48, h: 24 },
            255,
        )?;
        Ok(true)
    }
    pub fn reading_veil(&mut self, alpha: i32) -> Result<(), String> {
        let result = self.images.builtin(super::BuiltinImage::ReadingVeil);
        let image = self.ui.resource(result)?;
        self.ui.image_region_filtered(
            image.id,
            image.size,
            Rect {
                x: 0,
                y: 0,
                w: 4,
                h: 544,
            },
            Rect {
                x: 0,
                y: 0,
                w: 960,
                h: 544,
            },
            alpha,
            crate::render2d::Filter::Linear,
        )
    }
    pub fn record(&mut self, x: i32, y: i32, radius: i32) -> Result<(), String> {
        let rect = (|| {
            if radius <= 0 {
                return Err("Invalid record radius".to_owned());
            }
            Ok(Rect {
                x: x.checked_sub(radius).ok_or("Record x overflow")?,
                y: y.checked_sub(radius).ok_or("Record y overflow")?,
                w: radius.checked_mul(2).ok_or("Record size overflow")?,
                h: radius.checked_mul(2).ok_or("Record size overflow")?,
            })
        })();
        let rect = self.ui.resource(rect)?;
        let result = self.images.builtin(super::BuiltinImage::Record);
        let image = self.ui.resource(result)?;
        self.ui.image(image.id, image.size, rect, 255, 0)
    }
    pub fn wait_cursor(&mut self, rect: Rect, frame: i32, turning: bool) -> Result<bool, String> {
        if !(0..105).contains(&frame) {
            return Ok(false);
        }
        let result = self
            .images
            .optional("gui/remake-wait-cursor.png", ImageFilter::default());
        let Some(image) = self.ui.resource(result)? else {
            return Ok(false);
        };
        if image.size != (210, 182) {
            return Ok(false);
        }
        self.ui.image_region(
            image.id,
            image.size,
            Rect {
                x: frame % 15 * 14,
                y: (frame / 15 + if turning { 7 } else { 0 }) * 13,
                w: 14,
                h: 13,
            },
            rect,
            if turning { 128 } else { 255 },
        )?;
        Ok(true)
    }
    pub fn image_view(&mut self, path: &str) -> Result<super::ImageView, String> {
        let result = self.images.get(path, self.filter);
        self.ui.resource(result)
    }
    pub fn image_size(&mut self, path: &str) -> Result<(u32, u32), String> {
        let result = self.images.get(path, self.filter).map(|v| v.size);
        self.ui.resource(result)
    }
    pub fn stage_image(&mut self, path: &str, dst: Rect, mode: i32) -> Result<i32, String> {
        let result = self.images.get(path, self.filter);
        let image = self.ui.resource(result)?;
        self.ui.image(image.id, image.size, dst, 255, mode)?;
        Ok(image.luma)
    }
}
