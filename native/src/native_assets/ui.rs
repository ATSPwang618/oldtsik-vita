//! First Media-compatible paint adapter. Coordinates and fit/crop rules mirror
//! platform/media.c; multimedia/lifecycle/render-target interfaces are NOT stubs
//! here and remain on the working backend until separately implemented.
use super::{TextFrame, TextStyle, TextureUpload};
use crate::{
    render2d::{Blend, Color, Error, Filter, Rect as DrawRect, TextureId},
    ui::Rect,
};

pub struct NativeUi<'a, 'f, U: TextureUpload> {
    frame: &'a mut TextFrame<'f, U>,
}
impl<'a, 'f, U: TextureUpload> NativeUi<'a, 'f, U> {
    pub fn new(frame: &'a mut TextFrame<'f, U>) -> Self {
        Self { frame }
    }
    fn rgba(&mut self, c: (i32, i32, i32, i32)) -> Result<Color, String> {
        if [c.0, c.1, c.2, c.3].iter().any(|n| !(0..=255).contains(n)) {
            return self
                .frame
                .checked(Err("UI colour component out of range".into()));
        }
        Ok(Color::rgba(c.0 as u8, c.1 as u8, c.2 as u8, c.3 as u8))
    }
    pub fn clear(&mut self, c: (i32, i32, i32)) -> Result<(), String> {
        let color = self.rgba((c.0, c.1, c.2, 255))?;
        self.frame.geometry(|e| e.clear_surface(color))
    }
    pub fn rounded(&mut self, r: Rect, radius: i32, c: (i32, i32, i32, i32)) -> Result<(), String> {
        let color = self.rgba(c)?;
        self.frame.geometry(|e| {
            e.rounded(
                DrawRect::new(r.x as f32, r.y as f32, r.w as f32, r.h as f32),
                radius.max(0) as u32,
                color,
                Blend::Alpha,
            )
        })
    }
    pub(crate) fn resource<V>(&mut self, result: Result<V, String>) -> Result<V, String> {
        self.frame.checked(result)
    }
    pub fn rect(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        c: (i32, i32, i32, i32),
    ) -> Result<(), String> {
        let color = self.rgba(c)?;
        self.frame.geometry(|e| {
            e.fill(
                DrawRect::new(x as f32, y as f32, w as f32, h as f32),
                color,
                Blend::Alpha,
            )
        })
    }
    /// SDL_RenderDrawLine includes the final pixel, unlike a rectangle's width.
    pub fn line(&mut self, x: i32, y: i32, w: i32, c: (i32, i32, i32, i32)) -> Result<(), String> {
        let end = x as i64 + w as i64;
        let start = (x as i64).min(end);
        let width = (w as i64).abs() + 1;
        if end < i32::MIN as i64 || end > i32::MAX as i64 || width > i32::MAX as i64 {
            return self.frame.checked(Err("UI line range overflow".into()));
        }
        self.rect(start as i32, y, width as i32, 1, c)
    }
    pub fn clip(&mut self, r: Option<Rect>) -> Result<(), String> {
        self.frame.geometry(|e| {
            e.set_clip(r.map(|r| DrawRect::new(r.x as f32, r.y as f32, r.w as f32, r.h as f32)))
        })
    }
    pub fn width(&mut self, text: &str, size: i32, face: i32) -> Result<i32, String> {
        self.frame
            .ui_layout(text, size, face, true)
            .map(|(m, _)| m.width)
    }
    pub fn story_width(&mut self, glyph: char, size: i32, face: i32) -> Result<i32, String> {
        let mut bytes = [0u8; 4];
        self.frame
            .ui_layout(glyph.encode_utf8(&mut bytes), size, face, false)
            .map(|(m, _)| m.width)
    }
    /// Old TTF glyph coordinates point up; native ink bounds point down.
    pub fn text_midline(&mut self, text: &str, size: i32, face: i32) -> Result<i32, String> {
        self.frame.ui_layout(text, size, face, true).map(|(m, _)| {
            if m.ink_top == m.ink_bottom {
                size / 3
            } else {
                (-m.ink_bottom - m.ink_top + 1) / 2
            }
        })
    }
    pub fn text(
        &mut self,
        text: &str,
        x: i32,
        y: i32,
        size: i32,
        face: i32,
        c: (i32, i32, i32),
    ) -> Result<(), String> {
        self.caption(text, (x, y), (size, face), c, false, None)
    }
    pub fn baseline_text(
        &mut self,
        text: &str,
        pos: (i32, i32),
        font: (i32, i32),
        c: (i32, i32, i32),
    ) -> Result<(), String> {
        self.caption(text, pos, font, c, true, None)
    }
    /// Same outlined silhouette and warm gold fill as bg_title_text.
    pub fn title_highlight(
        &mut self,
        text: &str,
        x: i32,
        y: i32,
        size: i32,
        face: i32,
    ) -> Result<(), String> {
        self.caption(
            text,
            (x, y),
            (size, face),
            (255, 246, 213),
            false,
            Some((1, Color::rgba(20, 47, 84, 255))),
        )
    }
    #[allow(clippy::too_many_arguments)]
    fn caption(
        &mut self,
        text: &str,
        pos: (i32, i32),
        font: (i32, i32),
        c: (i32, i32, i32),
        baseline: bool,
        outline: Option<(u8, Color)>,
    ) -> Result<(), String> {
        let color = self.rgba((c.0, c.1, c.2, 255))?;
        let (m, face) = self.frame.ui_layout(text, font.0, font.1, true)?;
        let origin = (
            pos.0 as f32,
            pos.1 as f32 + if baseline { 0.0 } else { m.ascent as f32 },
        );
        self.frame
            .ui_text(
                text,
                origin,
                TextStyle {
                    face,
                    size: font.0.clamp(8, 63) as u16,
                    tracking: 0,
                    color,
                    outline,
                },
            )
            .map(|_| ())
    }
    /// Story passes a baseline and a raw preference face, NOT UI face remapping.
    pub fn story_glyph(
        &mut self,
        glyph: &str,
        pos: (i32, i32),
        font: (i32, i32),
        c: (i32, i32, i32),
        outline: i32,
        alpha: i32,
    ) -> Result<(), String> {
        let color = self.rgba((c.0, c.1, c.2, alpha))?;
        if glyph.chars().count() != 1 || !(0..=4).contains(&outline) {
            return self.frame.checked(Err(
                "Story glyph requires one scalar and outline 0..4".into()
            ));
        }
        let (_, face) = self.frame.ui_layout(glyph, font.0, font.1, false)?;
        self.frame
            .ui_text(
                glyph,
                (pos.0 as f32, pos.1 as f32),
                TextStyle {
                    face,
                    size: font.0.clamp(8, 63) as u16,
                    tracking: 0,
                    color,
                    outline: if outline == 0 {
                        None
                    } else {
                        Some((outline as u8, Color::rgba(12, 10, 14, alpha as u8)))
                    },
                },
            )
            .map(|_| ())
    }
    /// Image owner must retain its texture through ReadyTextFrame submission.
    /// mode: 0 stretch, 1 contain, 2 cover, with the legacy integer rounding.
    pub fn image(
        &mut self,
        id: TextureId,
        size: (u32, u32),
        dst: Rect,
        alpha: i32,
        mode: i32,
    ) -> Result<(), String> {
        if id.0 == 0
            || size.0 == 0
            || size.1 == 0
            || size.0 > 4096
            || size.1 > 4096
            || dst.w <= 0
            || dst.h <= 0
            || !(0..=2).contains(&mode)
        {
            return self
                .frame
                .checked(Err("Invalid UI image dimensions/handle/mode".into()));
        }
        let color = self.rgba((255, 255, 255, alpha))?;
        let (mut x, mut y, mut w, mut h) = (dst.x as i64, dst.y as i64, dst.w as i64, dst.h as i64);
        let (mut sx, mut sy, mut sw, mut sh) = (0i64, 0i64, size.0 as i64, size.1 as i64);
        if mode == 1 {
            let scale = (dst.w as f64 / size.0 as f64).min(dst.h as f64 / size.1 as f64);
            w = (size.0 as f64 * scale) as i64;
            h = (size.1 as f64 * scale) as i64;
            x += (dst.w as i64 - w) / 2;
            y += (dst.h as i64 - h) / 2;
        } else if mode == 2 {
            let aspect = dst.w as f64 / dst.h as f64;
            if size.0 as f64 / size.1 as f64 > aspect {
                sw = (size.1 as f64 * aspect) as i64;
                sx = (size.0 as i64 - sw) / 2;
            } else {
                sh = (size.0 as f64 / aspect) as i64;
                sy = (size.1 as i64 - sh) / 2;
            }
        }
        if w == 0 || h == 0 {
            return Ok(());
        }
        if sw == 0 || sh == 0 {
            return self
                .frame
                .checked(Err("UI image crop rounded to an empty source".into()));
        }
        self.frame.geometry(|e| {
            e.image(
                id,
                size,
                DrawRect::new(sx as f32, sy as f32, sw as f32, sh as f32),
                DrawRect::new(x as f32, y as f32, w as f32, h as f32),
                color,
                Blend::Alpha,
                Filter::Nearest,
            )
        })
    }
    pub fn image_region(
        &mut self,
        id: TextureId,
        size: (u32, u32),
        src: Rect,
        dst: Rect,
        alpha: i32,
    ) -> Result<(), String> {
        self.image_region_filtered(id, size, src, dst, alpha, Filter::Nearest)
    }
    pub fn image_region_filtered(
        &mut self,
        id: TextureId,
        size: (u32, u32),
        src: Rect,
        dst: Rect,
        alpha: i32,
        filter: Filter,
    ) -> Result<(), String> {
        let color = self.rgba((255, 255, 255, alpha))?;
        if id.0 == 0 {
            return self
                .frame
                .checked(Err("Reserved image texture handle".into()));
        }
        self.frame.geometry(|e| {
            e.image(
                id,
                size,
                DrawRect::new(src.x as f32, src.y as f32, src.w as f32, src.h as f32),
                DrawRect::new(dst.x as f32, dst.y as f32, dst.w as f32, dst.h as f32),
                color,
                Blend::Alpha,
                filter,
            )
        })
    }
    /// Direct geometry escape hatch remains checked/latching at the frame level.
    pub fn geometry(
        &mut self,
        encode: impl FnOnce(&mut crate::render2d::Encoder) -> Result<(), Error>,
    ) -> Result<(), String> {
        self.frame.geometry(encode)
    }
}
