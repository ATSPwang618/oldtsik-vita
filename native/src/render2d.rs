//! Bounded, backend-independent 2D command encoding. No SDL or Vita SDK types.
//! Rectangles are clipped on the CPU, including UV interpolation, so exact
//! pixel scissoring does not depend on GXM's tile-granular region clipping.

pub const MAX_QUADS: usize = 8192;
pub const MAX_DIMENSION: u32 = 4096;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidRect,
    InvalidSource,
    InvalidDimensions,
    Full,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color(pub [u8; 4]);
impl Color {
    pub const WHITE: Self = Self([255; 4]);
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self([r, g, b, a])
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    fn valid(self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.w.is_finite()
            && self.h.is_finite()
            && self.w >= 0.0
            && self.h >= 0.0
            && (self.x + self.w).is_finite()
            && (self.y + self.h).is_finite()
    }
    fn intersect(self, other: Self) -> Self {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        Self::new(
            x,
            y,
            ((self.x + self.w).min(other.x + other.w) - x).max(0.0),
            ((self.y + self.h).min(other.y + other.h) - y).max(0.0),
        )
    }
}
/// Opaque per-device handle. Zero is the device-owned white pixel. The device
/// validates generations and rejects foreign/stale/nonexistent handles.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureId(pub u32);
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blend {
    Replace = 0,
    Alpha = 1,
    Add = 2,
}
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    Nearest = 0,
    Linear = 1,
}
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Vertex {
    pub x: f32,
    pub y: f32,
    pub u: f32,
    pub v: f32,
    pub color: [u8; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Batch {
    pub texture: TextureId,
    pub blend: Blend,
    pub filter: Filter,
    pub first_quad: u32,
    pub quads: u32,
}
/// Only adjacent quads with identical texture, blending and filtering merge.
/// Colour is per vertex; clipping has already modified each quad's geometry.
/// No sorting: alpha compositing and painter's order must remain unchanged.
pub struct Encoder {
    width: u32,
    height: u32,
    clip: Option<Rect>,
    vertices: Vec<Vertex>,
    batches: Vec<Batch>,
}
impl Encoder {
    pub fn new(width: u32, height: u32) -> Result<Self, Error> {
        if width == 0 || height == 0 || width > MAX_DIMENSION || height > MAX_DIMENSION {
            return Err(Error::InvalidDimensions);
        }
        Ok(Self {
            width,
            height,
            clip: None,
            vertices: Vec::with_capacity(MAX_QUADS * 4),
            batches: Vec::with_capacity(MAX_QUADS),
        })
    }
    pub fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }
    pub fn vertices(&self) -> &[Vertex] {
        &self.vertices
    }
    pub fn batches(&self) -> &[Batch] {
        &self.batches
    }
    pub fn remaining_quads(&self) -> usize {
        MAX_QUADS - self.vertices.len() / 4
    }
    /// Append already-clipped owned geometry without losing painter order.
    /// Preflight dimensions/capacity before any mutation; preserve caller clip.
    pub fn append(&mut self, other: &Encoder) -> Result<(), Error> {
        if self.dimensions() != other.dimensions() {
            return Err(Error::InvalidDimensions);
        }
        if other.vertices.len() / 4 > self.remaining_quads() {
            return Err(Error::Full);
        }
        let base = (self.vertices.len() / 4) as u32;
        self.vertices.extend_from_slice(&other.vertices);
        for batch in &other.batches {
            let mut batch = *batch;
            batch.first_quad += base;
            if let Some(last) = self.batches.last_mut().filter(|b| {
                b.texture == batch.texture && b.blend == batch.blend && b.filter == batch.filter
            }) {
                last.quads += batch.quads;
            } else {
                self.batches.push(batch);
            }
        }
        Ok(())
    }
    pub fn clear_commands(&mut self) {
        self.vertices.clear();
        self.batches.clear();
        self.clip = None;
    }
    pub fn set_clip(&mut self, clip: Option<Rect>) -> Result<(), Error> {
        if clip.is_some_and(|r| !r.valid()) {
            return Err(Error::InvalidRect);
        }
        self.clip = clip;
        Ok(())
    }
    /// Matches SDL clear: ignore the current clip, but preserve it for later
    /// drawing. Replace blend overwrites earlier commands without sorting them.
    pub fn clear_surface(&mut self, color: Color) -> Result<(), Error> {
        let clip = self.clip.take();
        let result = self.fill(
            Rect::new(0.0, 0.0, self.width as f32, self.height as f32),
            color,
            Blend::Replace,
        );
        self.clip = clip;
        result
    }
    pub fn fill(&mut self, dst: Rect, color: Color, blend: Blend) -> Result<(), Error> {
        self.quad(
            TextureId(0),
            Rect::new(0.0, 0.0, 1.0, 1.0),
            dst,
            color,
            blend,
            Filter::Nearest,
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub fn image(
        &mut self,
        texture: TextureId,
        size: (u32, u32),
        src: Rect,
        dst: Rect,
        color: Color,
        blend: Blend,
        filter: Filter,
    ) -> Result<(), Error> {
        if size.0 == 0
            || size.1 == 0
            || size.0 > MAX_DIMENSION
            || size.1 > MAX_DIMENSION
            || !src.valid()
            || src.x < 0.0
            || src.y < 0.0
            || src.x + src.w > size.0 as f32
            || src.y + src.h > size.1 as f32
        {
            return Err(Error::InvalidSource);
        }
        self.quad(
            texture,
            Rect::new(
                src.x / size.0 as f32,
                src.y / size.1 as f32,
                src.w / size.0 as f32,
                src.h / size.1 as f32,
            ),
            dst,
            color,
            blend,
            filter,
        )
    }
    fn quad(
        &mut self,
        texture: TextureId,
        uv: Rect,
        dst: Rect,
        color: Color,
        blend: Blend,
        filter: Filter,
    ) -> Result<(), Error> {
        if !dst.valid() {
            return Err(Error::InvalidRect);
        }
        if dst.w == 0.0 || dst.h == 0.0 {
            return Ok(());
        }
        let bounds = Rect::new(0.0, 0.0, self.width as f32, self.height as f32);
        let clip = dst.intersect(self.clip.map_or(bounds, |r| r.intersect(bounds)));
        if clip.w == 0.0 || clip.h == 0.0 {
            return Ok(());
        }
        if self.vertices.len() / 4 == MAX_QUADS {
            return Err(Error::Full);
        }
        let x0 = clip.x;
        let y0 = clip.y;
        let x1 = x0 + clip.w;
        let y1 = y0 + clip.h;
        let u0 = (uv.x + ((x0 - dst.x) / dst.w) * uv.w).clamp(0.0, 1.0);
        let u1 = (uv.x + ((x1 - dst.x) / dst.w) * uv.w).clamp(0.0, 1.0);
        let v0 = (uv.y + ((y0 - dst.y) / dst.h) * uv.h).clamp(0.0, 1.0);
        let v1 = (uv.y + ((y1 - dst.y) / dst.h) * uv.h).clamp(0.0, 1.0);
        let first_quad = (self.vertices.len() / 4) as u32;
        self.vertices.extend_from_slice(&[
            Vertex {
                x: x0,
                y: y0,
                u: u0,
                v: v0,
                color: color.0,
            },
            Vertex {
                x: x1,
                y: y0,
                u: u1,
                v: v0,
                color: color.0,
            },
            Vertex {
                x: x0,
                y: y1,
                u: u0,
                v: v1,
                color: color.0,
            },
            Vertex {
                x: x1,
                y: y1,
                u: u1,
                v: v1,
                color: color.0,
            },
        ]);
        if let Some(batch) = self
            .batches
            .last_mut()
            .filter(|b| b.texture == texture && b.blend == blend && b.filter == filter)
        {
            batch.quads += 1;
        } else {
            self.batches.push(Batch {
                texture,
                blend,
                filter,
                first_quad,
                quads: 1,
            });
        }
        Ok(())
    }
    /// Same non-overlapping scanline strips as the established moonlit panels,
    /// but all compatible strips are submitted as one native draw batch.
    pub fn rounded(
        &mut self,
        r: Rect,
        radius: u32,
        color: Color,
        blend: Blend,
    ) -> Result<(), Error> {
        if !r.valid() {
            return Err(Error::InvalidRect);
        }
        let radius = radius
            .min(MAX_DIMENSION)
            .min((r.w / 2.0) as u32)
            .min((r.h / 2.0) as u32);
        if radius == 0 {
            return self.fill(r, color, blend);
        }
        let old_v = self.vertices.len();
        let old_b = self.batches.len();
        let old_last = self.batches.last().copied();
        let result = (|| {
            let radius = radius as i32;
            let inset = |y: i32| {
                let twice = 2 * radius - 1 - 2 * y;
                (0..radius)
                    .find(|&x| {
                        let dx = 2 * radius - 1 - 2 * x;
                        dx * dx + twice * twice <= 4 * radius * radius
                    })
                    .unwrap_or(radius)
            };
            let mut y = 0;
            while y < radius {
                let left = inset(y);
                let mut end = y + 1;
                while end < radius && inset(end) == left {
                    end += 1;
                }
                self.fill(
                    Rect::new(
                        r.x + left as f32,
                        r.y + y as f32,
                        r.w - 2.0 * left as f32,
                        (end - y) as f32,
                    ),
                    color,
                    blend,
                )?;
                self.fill(
                    Rect::new(
                        r.x + left as f32,
                        r.y + r.h - end as f32,
                        r.w - 2.0 * left as f32,
                        (end - y) as f32,
                    ),
                    color,
                    blend,
                )?;
                y = end;
            }
            if r.h > 2.0 * radius as f32 {
                self.fill(
                    Rect::new(r.x, r.y + radius as f32, r.w, r.h - 2.0 * radius as f32),
                    color,
                    blend,
                )?;
            }
            Ok(())
        })();
        if result.is_err() {
            self.vertices.truncate(old_v);
            self.batches.truncate(old_b);
            if let Some(last) = old_last {
                self.batches[old_b - 1] = last;
            }
        }
        result
    }
}
