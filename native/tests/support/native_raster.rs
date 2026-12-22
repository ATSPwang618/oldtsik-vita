//! Test-only CPU quad sampler; not GXM emulation or hardware acceptance.
use blueglass_native::{
    native_assets::{Dirty, ImageUpload, SceneDevice, TextureUpload},
    render2d::{Blend, Color, Encoder, Filter, TextureId},
};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};
struct Pixels {
    w: u32,
    h: u32,
    rgba: Vec<u8>,
}
#[derive(Default)]
struct State {
    next: u32,
    textures: BTreeMap<u32, Pixels>,
    screen: Vec<u8>,
    #[cfg(feature = "native-frontend")]
    presents: usize,
}
#[derive(Clone, Default)]
pub struct Raster(Rc<RefCell<State>>);
impl Raster {
    #[cfg(feature = "native-frontend")]
    pub fn presents(&self) -> usize {
        self.0.borrow().presents
    }
    fn upload_pixels(&self, w: u32, h: u32, p: &[u8]) -> TextureId {
        let mut s = self.0.borrow_mut();
        s.next += 1;
        let id = s.next;
        s.textures.insert(
            id,
            Pixels {
                w,
                h,
                rgba: p.into(),
            },
        );
        TextureId(id)
    }
    pub fn differences(&self, reference: &[u8]) -> Vec<(usize, usize, [u8; 3], [u8; 3])> {
        let s = self.0.borrow();
        s.screen
            .as_chunks::<4>()
            .0
            .iter()
            .zip(reference.as_chunks::<4>().0)
            .enumerate()
            .filter_map(|(i, (a, b))| {
                ((0..3).any(|c| a[c].abs_diff(b[c]) > 3)).then_some((
                    i % 960,
                    i / 960,
                    [a[0], a[1], a[2]],
                    [b[0], b[1], b[2]],
                ))
            })
            .take(12)
            .collect()
    }
    pub fn compare(&self, reference: &[u8]) -> (u8, usize, u64) {
        let s = self.0.borrow();
        assert_eq!(s.screen.len(), reference.len());
        let mut max = 0;
        let mut count = 0;
        let mut total = 0;
        for (a, b) in s
            .screen
            .as_chunks::<4>()
            .0
            .iter()
            .zip(reference.as_chunks::<4>().0)
        {
            let delta = (0..3).map(|c| a[c].abs_diff(b[c])).max().unwrap();
            max = max.max(delta);
            if delta > 3 {
                count += 1;
            }
            total += delta as u64;
        }
        (max, count, total)
    }
}
impl TextureUpload for Raster {
    type Texture = TextureId;
    fn create(&mut self, s: u32, p: &[u8]) -> Result<TextureId, String> {
        Ok(self.upload_pixels(s, s, p))
    }
    fn update(&mut self, t: &mut TextureId, r: Dirty, p: &[u8]) -> Result<(), String> {
        let mut s = self.0.borrow_mut();
        let tex = s.textures.get_mut(&t.0).unwrap();
        for y in 0..r.height {
            let dst = (((r.y + y) * tex.w + r.x) * 4) as usize;
            let src = (y * r.width * 4) as usize;
            tex.rgba[dst..dst + r.width as usize * 4]
                .copy_from_slice(&p[src..src + r.width as usize * 4]);
        }
        Ok(())
    }
    fn id(t: &TextureId) -> TextureId {
        *t
    }
}
impl ImageUpload for Raster {
    type Texture = TextureId;
    fn upload(&mut self, w: u32, h: u32, p: &[u8]) -> Result<TextureId, String> {
        Ok(self.upload_pixels(w, h, p))
    }
    fn id(t: &TextureId) -> TextureId {
        *t
    }
}
impl SceneDevice for Raster {
    type Target = TextureId;
    fn target(&self) -> Result<TextureId, String> {
        Ok(self.upload_pixels(960, 544, &vec![0; 960 * 544 * 4]))
    }
    fn id(t: &TextureId) -> TextureId {
        *t
    }
    fn draw(&self, e: &Encoder, target: Option<&TextureId>, clear: Color) -> Result<(), String> {
        let mut s = self.0.borrow_mut();
        let mut pixels = vec![0u8; 960 * 544 * 4];
        for p in pixels.as_chunks_mut::<4>().0 {
            *p = clear.0;
        }
        for batch in e.batches() {
            let source = if batch.texture.0 == 0 {
                None
            } else {
                Some(s.textures.get(&batch.texture.0).ok_or("stale texture")?)
            };
            if target.is_some_and(|t| t.0 == batch.texture.0) {
                return Err("feedback loop".into());
            }
            for q in batch.first_quad..batch.first_quad + batch.quads {
                let v = &e.vertices()[q as usize * 4..q as usize * 4 + 4];
                for y in (v[0].y.ceil() as i32).max(0)..(v[3].y.ceil() as i32).min(544) {
                    for x in (v[0].x.ceil() as i32).max(0)..(v[3].x.ceil() as i32).min(960) {
                        let u = v[0].u
                            + (x as f32 + 0.5 - v[0].x) / (v[1].x - v[0].x) * (v[1].u - v[0].u);
                        let t = v[0].v
                            + (y as f32 + 0.5 - v[0].y) / (v[2].y - v[0].y) * (v[2].v - v[0].v);
                        let texel = if let Some(tex) = source {
                            let fixed_x =
                                software_nearest_axis(v[0].u, v[1].u, tex.w, v[0].x, v[1].x, x);
                            let fixed_y =
                                software_nearest_axis(v[0].v, v[2].v, tex.h, v[0].y, v[2].y, y);
                            if let (Filter::Nearest, Some(fixed_x), Some(fixed_y)) =
                                (batch.filter, fixed_x, fixed_y)
                            {
                                let sx = fixed_x.clamp(0, tex.w as i32 - 1) as usize;
                                let sy = fixed_y.clamp(0, tex.h as i32 - 1) as usize;
                                let index = (sy * tex.w as usize + sx) * 4;
                                std::array::from_fn(|c| tex.rgba[index + c] as f32)
                            } else {
                                sample(tex, u, t, batch.filter)
                            }
                        } else {
                            [255.0; 4]
                        };
                        let a = (texel[3] * v[0].color[3] as f32 / 255.0) as u32;
                        let i = (y as usize * 960 + x as usize) * 4;
                        for c in 0..3 {
                            let color = (texel[c] * v[0].color[c] as f32 / 255.0) as u32;
                            pixels[i + c] = match batch.blend {
                                Blend::Replace => color as u8,
                                Blend::Alpha => {
                                    ((color * a + pixels[i + c] as u32 * (255 - a)) / 255) as u8
                                }
                                Blend::Add => {
                                    (pixels[i + c] as u32 + color * a / 255).min(255) as u8
                                }
                            };
                        }
                        pixels[i + 3] = match batch.blend {
                            Blend::Replace => a as u8,
                            Blend::Alpha => {
                                (a + pixels[i + 3] as u32 * (255 - a) / 255).min(255) as u8
                            }
                            Blend::Add => pixels[i + 3],
                        };
                    }
                }
            }
        }
        if let Some(t) = target {
            s.textures.get_mut(&t.0).ok_or("stale target")?.rgba = pixels;
        } else {
            s.screen = pixels;
        }
        Ok(())
    }
}
fn sample(tex: &Pixels, u: f32, v: f32, filter: Filter) -> [f32; 4] {
    let get = |x: i32, y: i32, c: usize| {
        tex.rgba[((y.clamp(0, tex.h as i32 - 1) as u32 * tex.w
            + x.clamp(0, tex.w as i32 - 1) as u32)
            * 4) as usize
            + c] as f32
    };
    if filter == Filter::Nearest {
        return std::array::from_fn(|c| {
            get(
                (u * tex.w as f32).ceil() as i32 - 1,
                (v * tex.h as f32).ceil() as i32 - 1,
                c,
            )
        });
    }
    let x = u * tex.w as f32 - 0.5;
    let y = v * tex.h as f32 - 0.5;
    let xx = x.floor() as i32;
    let yy = y.floor() as i32;
    let fx = x - x.floor();
    let fy = y - y.floor();
    std::array::from_fn(|c| {
        (get(xx, yy, c) * (1.0 - fx) + get(xx + 1, yy, c) * fx) * (1.0 - fy)
            + (get(xx, yy + 1, c) * (1.0 - fx) + get(xx + 1, yy + 1, c) * fx) * fy
    })
}

#[cfg(feature = "native-frontend")]
impl blueglass_native::native_assets::PresentDevice for Raster {
    fn present(&self) -> Result<(), String> {
        self.0.borrow_mut().presents += 1;
        Ok(())
    }
}

#[cfg(feature = "native-frontend")]
impl blueglass_native::native_assets::ReadbackDevice for Raster {
    fn screenshot_png(&self) -> Result<Vec<u8>, String> {
        blueglass_native::native_assets::Png {
            width: 960,
            height: 544,
            rgba: self.0.borrow().screen.clone(),
        }
        .encode()
    }
}

#[test]
fn software_nearest_uses_truncated_step_not_only_low_side_exact_ties() {
    assert_eq!(
        software_nearest_axis(59.0 / 480.0, 421.0 / 480.0, 480, 0.0, 544.0, 542),
        Some(419)
    );
    assert_eq!(software_nearest_axis(0.0, 1.0, 640, 0.0, 960.0, 1), Some(0));
    assert_eq!(software_nearest_axis(0.0, 1.0, 640, 0.0, 320.0, 0), Some(1));
}

// SDL software reference uses a truncated 16.16 step (SDL_stretch.c,
// SDL_SCALE_NEAREST__START), not ideal float interpolation. This only models
// HOST reference sampling, not how physical GXM resolves nearest ties.
fn software_nearest_axis(
    a: f32,
    b: f32,
    size: u32,
    start: f32,
    end: f32,
    pixel: i32,
) -> Option<i32> {
    let (a, b) = (a * size as f32, b * size as f32);
    if [a, b, start, end]
        .iter()
        .any(|n| (n - n.round()).abs() > 0.001)
    {
        return None;
    }
    let source = (b.round() - a.round()) as i64;
    let destination = (end - start).round() as i64;
    if source <= 0 || destination <= 0 {
        return None;
    }
    let step = (source << 16) / destination;
    Some(
        a.round() as i32 + ((step / 2 + (pixel as i64 - start.round() as i64) * step) >> 16) as i32,
    )
}

#[cfg(feature = "native-frontend")]
impl blueglass_native::native_assets::VideoDevice for Raster {
    fn capture_video(
        &self,
        frame: &blueglass_native::native_assets::MappedFrame<'_>,
        target: &TextureId,
    ) -> Result<(), String> {
        let (w, h) = frame.dimensions();
        let data = unsafe { std::slice::from_raw_parts(frame.data(), frame.bytes()) };
        let mut state = self.0.borrow_mut();
        let dest = state
            .textures
            .get_mut(&target.0)
            .ok_or("Missing video target")?;
        if dest.w != 960 || dest.h != 544 {
            return Err("Wrong video target".into());
        }
        for y in 0..544 {
            let sy = y * 540 / 544;
            for x in 0..960 {
                let luma = data[sy * w as usize + x] as f32 - 16.0;
                let uv = (w * h) as usize + (sy / 2) * w as usize + (x / 2) * 2;
                let u = data[uv] as f32 - 128.0;
                let v = data[uv + 1] as f32 - 128.0;
                let rgb = [
                    1.164 * luma + 1.793 * v,
                    1.164 * luma - 0.213 * u - 0.533 * v,
                    1.164 * luma + 2.112 * u,
                ];
                let offset = (y * 960 + x) * 4;
                for (c, value) in rgb.into_iter().enumerate() {
                    dest.rgba[offset + c] = value.round().clamp(0.0, 255.0) as u8;
                }
                dest.rgba[offset + 3] = 255;
            }
        }
        Ok(())
    }
}
