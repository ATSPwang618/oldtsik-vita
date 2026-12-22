//! Host-only differential checks against the actual, unchanged SDL Media.
//! Both optional host backends may coexist here; native-gxm remains off.
#![cfg(all(feature = "native-assets", feature = "test-input"))]
use blueglass_native::{
    native_assets::{
        Dirty, Fonts, ImageCache, ImageUpload, NativeUi, Painter, TextCache, TextureUpload,
    },
    pak::Data,
    platform::Media,
    render2d::TextureId,
};
use std::{cell::RefCell, collections::HashMap, rc::Rc};
type Pages = Rc<RefCell<HashMap<u32, (u32, u32, Vec<u8>)>>>;
#[derive(Default)]
struct Upload {
    next: u32,
    pages: Pages,
}
impl TextureUpload for Upload {
    type Texture = TextureId;
    fn create(&mut self, side: u32, rgba: &[u8]) -> Result<TextureId, String> {
        self.next += 1;
        self.pages
            .borrow_mut()
            .insert(self.next, (side, side, rgba.to_vec()));
        Ok(TextureId(self.next))
    }
    fn update(&mut self, t: &mut TextureId, r: Dirty, rgba: &[u8]) -> Result<(), String> {
        let mut pages = self.pages.borrow_mut();
        let (side, _, pixels) = pages.get_mut(&t.0).unwrap();
        for y in 0..r.height {
            let dst = (((r.y + y) * (*side) + r.x) * 4) as usize;
            let src = (y * r.width * 4) as usize;
            pixels[dst..dst + (r.width * 4) as usize]
                .copy_from_slice(&rgba[src..src + (r.width * 4) as usize]);
        }
        Ok(())
    }
    fn id(t: &TextureId) -> TextureId {
        *t
    }
}
impl ImageUpload for Upload {
    type Texture = TextureId;
    fn upload(&mut self, w: u32, h: u32, rgba: &[u8]) -> Result<TextureId, String> {
        self.next += 1;
        self.pages
            .borrow_mut()
            .insert(self.next, (w, h, rgba.to_vec()));
        Ok(TextureId(self.next))
    }
    fn id(t: &TextureId) -> TextureId {
        *t
    }
}
// CPU nearest-sampling oracle, NOT a GXM simulator or device acceptance test.
fn native_pixels(commands: &blueglass_native::render2d::Encoder, pages: &Pages) -> Vec<u8> {
    native_pixels_with_ties(commands, pages, false, false)
}
fn native_pixels_with_ties(
    commands: &blueglass_native::render2d::Encoder,
    pages: &Pages,
    low_x: bool,
    low_y: bool,
) -> Vec<u8> {
    let mut pixels = vec![0u8; 960 * 544 * 3];
    let pages = pages.borrow();
    for batch in commands.batches() {
        for q in batch.first_quad..batch.first_quad + batch.quads {
            let v = &commands.vertices()[q as usize * 4..q as usize * 4 + 4];
            let (side, height, source) = &pages[&batch.texture.0];
            for y in (v[0].y as i32).max(0)..(v[3].y as i32).min(544) {
                for x in (v[0].x as i32).max(0)..(v[3].x as i32).min(960) {
                    let u =
                        v[0].u + (x as f32 + 0.5 - v[0].x) / (v[1].x - v[0].x) * (v[1].u - v[0].u);
                    let t =
                        v[0].v + (y as f32 + 0.5 - v[0].y) / (v[2].y - v[0].y) * (v[2].v - v[0].v);
                    let texel = if batch.filter == blueglass_native::render2d::Filter::Nearest {
                        let sx = u * (*side) as f32;
                        let sy = t * (*height) as f32;
                        let index = |x: f32, n: u32, low: bool| {
                            let i = x as usize;
                            let i = if low && x.fract() == 0.0 && i > 0 {
                                i - 1
                            } else {
                                i
                            };
                            i.min(n as usize - 1)
                        };
                        let sx = index(sx, *side, low_x);
                        let sy = index(sy, *height, low_y);
                        std::array::from_fn::<_, 4, _>(|c| {
                            source[(sy * (*side) as usize + sx) * 4 + c] as f32
                        })
                    } else {
                        let sx = u * (*side) as f32 - 0.5;
                        let sy = t * (*height) as f32 - 0.5;
                        let x0 = sx.floor();
                        let y0 = sy.floor();
                        let fx = sx - x0;
                        let fy = sy - y0;
                        std::array::from_fn::<_, 4, _>(|c| {
                            let get = |x: f32, y: f32| {
                                source[((y.clamp(0.0, (*height - 1) as f32) as usize)
                                    * (*side) as usize
                                    + x.clamp(0.0, (*side - 1) as f32) as usize)
                                    * 4
                                    + c] as f32
                            };
                            (get(x0, y0) * (1.0 - fx) + get(x0 + 1.0, y0) * fx) * (1.0 - fy)
                                + (get(x0, y0 + 1.0) * (1.0 - fx) + get(x0 + 1.0, y0 + 1.0) * fx)
                                    * fy
                        })
                    };
                    let a = texel[3] as u32 * v[0].color[3] as u32 / 255;
                    for (c, texel) in texel.iter().enumerate().take(3) {
                        let i = (y as usize * 960 + x as usize) * 3 + c;
                        let color = *texel as u32 * v[0].color[c] as u32 / 255;
                        pixels[i] = ((color * a + pixels[i] as u32 * (255 - a)) / 255) as u8;
                    }
                }
            }
        }
    }
    pixels
}
#[test]
fn native_ui_metrics_match_existing_sdl_media_on_original_fixtures() {
    std::env::set_var("SDL_VIDEODRIVER", "dummy");
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let root = std::env::temp_dir().join(format!("oldtsik-ui-sdl-{}", std::process::id()));
    std::fs::create_dir_all(root.join("fonts")).unwrap();
    for name in [
        "body.ttf",
        "heading.ttf",
        "jinling-bold.ttf",
        "jinling-fine.ttf",
        "jinwen-title-alt.ttf",
    ] {
        std::fs::write(
            root.join("fonts").join(name),
            include_bytes!("fixtures/native-overhang.ttf"),
        )
        .unwrap();
    }
    let media = Media::new(root.to_str().unwrap()).unwrap();
    let mut fonts = Fonts::new(Data::open(&root).unwrap());
    let upload = Upload::default();
    let pages = upload.pages.clone();
    let mut cache = TextCache::new(upload, 512, 4).unwrap();
    let mut mismatches = Vec::new();
    for size in [-1, 12, 18, 24, 32, 48, 90] {
        for face in [0, 7] {
            for text in ["A", "AV", " A", "AV ", "月AV", "姬A", ""] {
                let reference = media.width(text, size, face);
                let mut width = 0;
                {
                    let _ready = cache
                        .encode_frame(&mut fonts, 960, 544, |f| {
                            width = NativeUi::new(f).width(text, size, face)?;
                            Ok(())
                        })
                        .unwrap();
                }
                if width != reference {
                    mismatches.push(format!(
                        "size={size} face={face} {text:?}: native={width} SDL={reference}"
                    ));
                }
            }
        }
    }
    // The original overhanging fixture checks both measured width AND origin,
    // unlike comparing two paths that share only the same measurement code.
    extern "C" {
        fn bg_baseline_text(
            text: *const std::ffi::c_char,
            x: i32,
            y: i32,
            size: i32,
            face: i32,
            r: i32,
            g: i32,
            b: i32,
        );
        fn bg_title_text(text: *const std::ffi::c_char, x: i32, y: i32, size: i32, face: i32);
        fn bg_story_glyph(
            text: *const std::ffi::c_char,
            x: i32,
            y: i32,
            size: i32,
            face: i32,
            r: i32,
            g: i32,
            b: i32,
            outline: i32,
            alpha: i32,
        );
    }
    let mut raster_cases = 0;
    for mode in 0..4 {
        for text in ["A", "AV", "月"] {
            if mode == 3 && text == "AV" {
                continue;
            }
            media.clear((0, 0, 0));
            let c = std::ffi::CString::new(text).unwrap();
            match mode {
                0 => media.text(text, 20, 20, 24, 0, (255, 255, 255)),
                1 => unsafe { bg_baseline_text(c.as_ptr(), 20, 50, 24, 4, 255, 255, 255) },
                2 => unsafe { bg_title_text(c.as_ptr(), 20, 20, 24, 7) },
                _ => unsafe { bg_story_glyph(c.as_ptr(), 20, 50, 24, 4, 240, 230, 220, 1, 128) },
            }
            let shot = root.join("comparison.png");
            media.screenshot(shot.to_str().unwrap()).unwrap();
            let reference =
                blueglass_native::native_assets::Png::decode(&std::fs::read(&shot).unwrap())
                    .unwrap();
            let ready = cache
                .encode_frame(&mut fonts, 960, 544, |f| {
                    let mut ui = NativeUi::new(f);
                    match mode {
                        0 => ui.text(text, 20, 20, 24, 0, (255, 255, 255)),
                        1 => ui.baseline_text(text, (20, 50), (24, 0), (255, 255, 255)),
                        2 => ui.title_highlight(text, 20, 20, 24, 7),
                        _ => ui.story_glyph(text, (20, 50), (24, 4), (240, 230, 220), 1, 128),
                    }
                })
                .unwrap();
            let native = native_pixels(ready.commands(), &pages);
            let mut mask_differences = 0;
            let mut max_colour_error = 0;
            for (i, rgb) in native.as_chunks::<3>().0.iter().enumerate() {
                let reference = &reference.rgba[i * 4..i * 4 + 3];
                if rgb.iter().any(|n| *n > 0) != reference.iter().any(|n| *n > 0) {
                    mask_differences += 1;
                }
                for c in 0..3 {
                    max_colour_error =
                        max_colour_error.max((rgb[c] as i32 - reference[c] as i32).abs());
                }
            }
            assert_eq!(
                mask_differences, 0,
                "mode={mode} text={text:?}, max channel error={max_colour_error}"
            );
            // Every case, including overlapping caption coverage, is strict.
            assert!(
                max_colour_error <= 3,
                "mode={mode} text={text:?}, max channel error={max_colour_error}"
            );
            raster_cases += 1;
        }
    }
    // Compare the path/image cache adapter with the old image renderer as well.
    // Every odd-destination pixel is checked. At an EXACT nearest-neighbour
    // equidistance, test the finite set of equally close texels: SDL's software
    // fixed-point phase and GPU float interpolation can choose opposite sides.
    // Non-ties have one candidate, no epsilon and no increased RGB tolerance.
    let image_file = root.join("image.png");
    std::fs::write(&image_file, include_bytes!("fixtures/native-pixel.png")).unwrap();
    let images_upload = Upload::default();
    let images_pages = images_upload.pages.clone();
    let data = Data::open(&root).unwrap();
    let mut painter = Painter::new(
        Fonts::new(data.clone()),
        TextCache::new(Upload::default(), 128, 1).unwrap(),
        ImageCache::new(data, images_upload, 16384).unwrap(),
    );
    for mode in 0..3 {
        for alpha in [128, 255] {
            media.clear((0, 0, 0));
            media
                .image(image_file.to_str().unwrap(), 20, 20, 9, 7, alpha, mode)
                .unwrap();
            let shot = root.join("image-reference.png");
            media.screenshot(shot.to_str().unwrap()).unwrap();
            let reference =
                blueglass_native::native_assets::Png::decode(&std::fs::read(shot).unwrap())
                    .unwrap();
            let ready = painter
                .encode_frame(960, 544, |p| {
                    p.image(
                        "image.png",
                        blueglass_native::ui::Rect {
                            x: 20,
                            y: 20,
                            w: 9,
                            h: 7,
                        },
                        alpha,
                        mode,
                    )
                })
                .unwrap();
            let candidates = [(false, false), (true, false), (false, true), (true, true)]
                .map(|(x, y)| native_pixels_with_ties(ready.commands(), &images_pages, x, y));
            let mut max_delta = 0;
            let mut tie_pixels = 0;
            for i in 0..960 * 544 {
                let delta = |pixels: &Vec<u8>| {
                    (0..3)
                        .map(|c| pixels[i * 3 + c].abs_diff(reference.rgba[i * 4 + c]))
                        .max()
                        .unwrap()
                };
                let direct = delta(&candidates[0]);
                let closest = candidates.iter().map(delta).min().unwrap();
                if direct > 3 && closest <= 3 {
                    tie_pixels += 1;
                }
                max_delta = max_delta.max(closest);
            }
            assert!(
                max_delta <= 3,
                "image mode={mode} alpha={alpha} max nearest-candidate channel delta={max_delta}"
            );
            println!("IMAGE DIFFERENTIAL mode={mode} alpha={alpha}: exact-tie pixels={tie_pixels}, max channel delta={max_delta}");
        }
    }
    println!("SYNTHETIC UI DIFFERENTIAL: 98 width cases + {raster_cases} raster cases + 6 image cases (CPU oracle vs unchanged host SDL)");
    drop(painter);
    drop(media);
    drop(cache);
    drop(fonts);
    std::fs::remove_dir_all(root).unwrap();
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

#[test]
#[ignore = "requires BG_NATIVE_ASSET_ROOT; read-only local font/SDL metric comparison"]
fn local_native_ui_metrics_match_existing_sdl_on_player_fonts() {
    std::env::set_var("SDL_VIDEODRIVER", "dummy");
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let root = std::env::var("BG_NATIVE_ASSET_ROOT").unwrap();
    let media = Media::new(&root).unwrap();
    let mut fonts = Fonts::new(Data::open(std::path::Path::new(&root)).unwrap());
    let upload = Upload::default();
    let pages = upload.pages.clone();
    let mut cache = TextCache::new(upload, 512, 4).unwrap();
    let mut mismatches = Vec::new();
    let mut comparisons = 0;
    extern "C" {
        fn bg_text_midline(text: *const std::ffi::c_char, size: i32, face: i32) -> i32;
    }
    for size in [18, 24, 32, 48] {
        for face in [0, 7] {
            for text in [
                "物语开始",
                "选项设置",
                "月光静静地落在窗边。",
                "AVWA",
                "gj()",
                " AV ",
            ] {
                let width_ref = media.width(text, size, face);
                let c = std::ffi::CString::new(text).unwrap();
                let mid_ref =
                    unsafe { bg_text_midline(c.as_ptr(), size, if face == 0 { 4 } else { 7 }) };
                let mut observed = (0, 0);
                {
                    let _ready = cache
                        .encode_frame(&mut fonts, 960, 544, |f| {
                            let mut ui = NativeUi::new(f);
                            observed = (
                                ui.width(text, size, face)?,
                                ui.text_midline(text, size, face)?,
                            );
                            Ok(())
                        })
                        .unwrap();
                }
                comparisons += 1;
                if observed != (width_ref, mid_ref) {
                    mismatches.push(format!(
                        "size={size} face={face} {text:?}: native={observed:?} SDL={:?}",
                        (width_ref, mid_ref)
                    ));
                }
            }
        }
    }
    let shots = std::env::temp_dir().join(format!("oldtsik-local-raster-{}", std::process::id()));
    std::fs::create_dir(&shots).unwrap();
    let mut raster_cases = 0;
    for size in [24, 32] {
        for face in [0, 7] {
            for text in ["AVWA", "物语开始", "月光静静地落在窗边。"] {
                media.clear((0, 0, 0));
                media.text(text, 30, 30, size, face, (255, 255, 255));
                let shot = shots.join("reference.png");
                media.screenshot(shot.to_str().unwrap()).unwrap();
                let reference =
                    blueglass_native::native_assets::Png::decode(&std::fs::read(shot).unwrap())
                        .unwrap();
                let ready = cache
                    .encode_frame(&mut fonts, 960, 544, |f| {
                        NativeUi::new(f).text(text, 30, 30, size, face, (255, 255, 255))
                    })
                    .unwrap();
                let native = native_pixels(ready.commands(), &pages);
                let mut differing_mask = 0;
                let mut max_delta = 0;
                for (i, rgb) in native.as_chunks::<3>().0.iter().enumerate() {
                    let reference = &reference.rgba[i * 4..i * 4 + 3];
                    if rgb.iter().any(|v| *v > 0) != reference.iter().any(|v| *v > 0) {
                        differing_mask += 1;
                    }
                    for c in 0..3 {
                        max_delta = max_delta.max(rgb[c].abs_diff(reference[c]));
                    }
                }
                // Compare all RGB channels at the SAME existing tolerance of 3.
                // SDL's software framebuffer can quantize alpha=1 to black while
                // UNORM source-over leaves 1: zero/nonzero support is not an exact
                // coverage-mask oracle for these screenshots. Do not widen RGB
                // tolerance or change the original synthetic silhouette checks.
                if differing_mask > 0 {
                    println!("LOCAL QUANTIZATION size={size} face={face}: zero/nonzero differences={differing_mask}, max_channel_delta={max_delta}");
                }
                assert!(
                    max_delta <= 3,
                    "local size={size} face={face} {text:?} max channel delta={max_delta}"
                );
                raster_cases += 1;
            }
        }
    }
    let data = Data::open(std::path::Path::new(&root)).unwrap();
    let path = if data.packed() {
        "@tsipak/gui/title.png".to_owned()
    } else {
        std::path::Path::new(&root)
            .join("gui/title.png")
            .to_string_lossy()
            .into_owned()
    };
    let image_upload = Upload::default();
    let image_pages = image_upload.pages.clone();
    let mut painter = Painter::new(
        Fonts::new(data.clone()),
        TextCache::new(Upload::default(), 128, 1).unwrap(),
        ImageCache::new(data, image_upload, 16 * 1024 * 1024).unwrap(),
    );
    let filters = [
        blueglass_native::native_assets::ImageFilter::default(),
        blueglass_native::native_assets::ImageFilter {
            ambient: [128, 192, 255],
            mono: None,
        },
        blueglass_native::native_assets::ImageFilter {
            ambient: [255; 3],
            mono: Some([220, 190, 140]),
        },
    ];
    for filter in filters {
        media.filter(
            filter.mono.map(|c| (c[0] as i32, c[1] as i32, c[2] as i32)),
            (
                filter.ambient[0] as i32,
                filter.ambient[1] as i32,
                filter.ambient[2] as i32,
            ),
        );
        media.clear((0, 0, 0));
        media.image(&path, 0, 0, 960, 544, 255, 0).unwrap();
        let shot = shots.join("data-reference.png");
        media.screenshot(shot.to_str().unwrap()).unwrap();
        let reference =
            blueglass_native::native_assets::Png::decode(&std::fs::read(shot).unwrap()).unwrap();
        let ready = painter
            .encode_frame(960, 544, |p| {
                p.filter(filter);
                p.image(
                    &path,
                    blueglass_native::ui::Rect {
                        x: 0,
                        y: 0,
                        w: 960,
                        h: 544,
                    },
                    255,
                    0,
                )
            })
            .unwrap();
        let native = native_pixels(ready.commands(), &image_pages);
        let mut max_delta = 0;
        for (i, rgb) in native.as_chunks::<3>().0.iter().enumerate() {
            for (c, value) in rgb.iter().enumerate() {
                max_delta = max_delta.max(value.abs_diff(reference.rgba[i * 4 + c]));
            }
        }
        assert!(
            max_delta <= 3,
            "local image filter={filter:?}, max channel delta={max_delta}"
        );
    }
    std::fs::remove_dir_all(shots).unwrap();
    println!(
        "LOCAL UI METRIC COMPARISONS: {comparisons} cases; STRICT RASTER: {raster_cases} cases; FULL-SIZE DATA IMAGE/FILTER: 3 cases"
    );
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}
