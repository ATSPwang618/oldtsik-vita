#![cfg(feature = "native-assets")]
use blueglass_native::{
    native_assets::{Atlas, Dirty, Fonts, NativeUi, TextCache, TextureUpload},
    pak::Data,
    render2d::TextureId,
    ui::Rect,
};
#[derive(Default)]
struct Upload(u32);
impl TextureUpload for Upload {
    type Texture = TextureId;
    fn create(&mut self, side: u32, pixels: &[u8]) -> Result<TextureId, String> {
        assert_eq!(pixels.len(), (side * side * 4) as usize);
        self.0 += 1;
        Ok(TextureId(self.0))
    }
    fn update(&mut self, _: &mut TextureId, r: Dirty, pixels: &[u8]) -> Result<(), String> {
        assert_eq!(pixels.len(), (r.width * r.height * 4) as usize);
        Ok(())
    }
    fn id(t: &TextureId) -> TextureId {
        *t
    }
}
fn fixture() -> (std::path::PathBuf, Fonts) {
    let root = std::env::temp_dir().join(format!(
        "oldtsik-ui-adapter-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(root.join("fonts")).unwrap();
    for n in ["jinling-bold.ttf", "jinwen-title-alt.ttf"] {
        std::fs::write(
            root.join("fonts").join(n),
            include_bytes!("fixtures/native-geometry.ttf"),
        )
        .unwrap();
    }
    (root.clone(), Fonts::new(Data::open(&root).unwrap()))
}
#[test]
fn top_baseline_midline_and_width_use_the_same_jinling_glyphs() {
    let (root, mut fonts) = fixture();
    let mut cache = TextCache::new(Upload::default(), 128, 2).unwrap();
    let expected = fonts
        .prepare(&mut Atlas::new(128, 2).unwrap(), "AV", 4, 24, 0)
        .unwrap();
    let mut observed = None;
    let ready = cache
        .encode_frame(&mut fonts, 960, 544, |frame| {
            let mut ui = NativeUi::new(frame);
            ui.text("AV", 10, 30, 24, 0, (120, 130, 140))?;
            ui.baseline_text(
                "AV",
                (10, 30 + expected.metrics.ascent),
                (24, 0),
                (120, 130, 140),
            )?;
            observed = Some((ui.width("AV", 24, 0)?, ui.text_midline("AV", 24, 0)?));
            Ok(())
        })
        .unwrap();
    let v = ready.commands().vertices();
    assert_eq!(v.len(), 16);
    for i in 0..8 {
        assert_eq!(
            (v[i].x, v[i].y, v[i].u, v[i].v, v[i].color),
            (
                v[i + 8].x,
                v[i + 8].y,
                v[i + 8].u,
                v[i + 8].v,
                v[i + 8].color
            )
        );
    }
    assert_eq!(v[0].x, 10.0 + expected.glyphs[0].slot.left as f32);
    assert_eq!(
        v[0].y,
        (30 + expected.metrics.ascent - expected.glyphs[0].slot.top) as f32
    );
    assert_eq!(
        observed.unwrap(),
        (
            expected.metrics.width,
            (-expected.metrics.ink_bottom - expected.metrics.ink_top + 1) / 2
        )
    );
    drop(ready);
    drop(cache);
    drop(fonts);
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn line_includes_endpoint_clip_is_exact_and_negative_extents_poison_the_frame() {
    let (root, mut fonts) = fixture();
    let mut cache = TextCache::new(Upload::default(), 128, 1).unwrap();
    let ready = cache
        .encode_frame(&mut fonts, 960, 544, |f| {
            let mut ui = NativeUi::new(f);
            ui.line(10, 20, 4, (10, 20, 30, 255))?;
            ui.clip(Some(Rect {
                x: 12,
                y: 30,
                w: 2,
                h: 3,
            }))?;
            ui.rect(10, 28, 8, 8, (10, 20, 30, 128))?;
            ui.clip(None)?;
            ui.line(30, 40, 0, (10, 20, 30, 255))?;
            Ok(())
        })
        .unwrap();
    let v = ready.commands().vertices();
    assert_eq!(v.len(), 12);
    assert_eq!((v[0].x, v[1].x, v[2].y), (10.0, 15.0, 21.0));
    assert_eq!((v[4].x, v[4].y, v[7].x, v[7].y), (12.0, 30.0, 14.0, 33.0));
    assert_eq!((v[8].x, v[9].x), (30.0, 31.0));
    drop(ready);
    let failed = cache.encode_frame(&mut fonts, 960, 544, |f| {
        let mut ui = NativeUi::new(f);
        let _ = ui.rect(0, 0, -3, 10, (1, 2, 3, 4));
        Ok(())
    });
    assert!(failed.is_err());
    drop(failed);
    drop(cache);
    drop(fonts);
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn image_stretch_fit_cover_preserve_integer_rounding_and_clip_uv() {
    let (root, mut fonts) = fixture();
    let mut cache = TextCache::new(Upload::default(), 128, 1).unwrap();
    let ready = cache
        .encode_frame(&mut fonts, 960, 544, |f| {
            let mut ui = NativeUi::new(f);
            ui.image(
                TextureId(20),
                (8, 4),
                Rect {
                    x: 10,
                    y: 20,
                    w: 11,
                    h: 11,
                },
                128,
                0,
            )?;
            ui.image(
                TextureId(20),
                (8, 4),
                Rect {
                    x: 30,
                    y: 20,
                    w: 11,
                    h: 11,
                },
                255,
                1,
            )?;
            ui.image(
                TextureId(20),
                (8, 4),
                Rect {
                    x: 50,
                    y: 20,
                    w: 11,
                    h: 11,
                },
                255,
                2,
            )?;
            ui.clip(Some(Rect {
                x: 72,
                y: 20,
                w: 4,
                h: 4,
            }))?;
            ui.image(
                TextureId(20),
                (8, 4),
                Rect {
                    x: 70,
                    y: 20,
                    w: 8,
                    h: 4,
                },
                255,
                0,
            )?;
            Ok(())
        })
        .unwrap();
    let v = ready.commands().vertices();
    assert_eq!(v.len(), 16);
    assert_eq!(
        (v[0].x, v[0].y, v[3].x, v[3].y, v[0].color[3]),
        (10.0, 20.0, 21.0, 31.0, 128)
    );
    assert_eq!((v[4].x, v[4].y, v[7].x, v[7].y), (30.0, 23.0, 41.0, 28.0));
    assert_eq!((v[8].u, v[9].u, v[8].v, v[10].v), (0.25, 0.75, 0.0, 1.0));
    assert_eq!(
        (v[12].x, v[13].x, v[12].u, v[13].u),
        (72.0, 76.0, 0.25, 0.75)
    );
    drop(ready);
    for mode in [-1, 3] {
        assert!(cache
            .encode_frame(&mut fonts, 960, 544, |f| {
                NativeUi::new(f).image(
                    TextureId(20),
                    (8, 4),
                    Rect {
                        x: 0,
                        y: 0,
                        w: 8,
                        h: 4,
                    },
                    255,
                    mode,
                )
            })
            .is_err());
    }
    drop(cache);
    drop(fonts);
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn title_highlight_uses_jinwen_and_story_alpha_does_not_change_cached_glyphs() {
    let (root, mut fonts) = fixture();
    let mut cache = TextCache::new(Upload::default(), 128, 2).unwrap();
    let ready = cache
        .encode_frame(&mut fonts, 960, 544, |f| {
            let mut ui = NativeUi::new(f);
            ui.title_highlight("月", 10, 20, 24, 7)?;
            ui.story_glyph("月", (10, 100), (24, 4), (240, 230, 220), 1, 128)?;
            Ok(())
        })
        .unwrap();
    let v = ready.commands().vertices();
    assert_eq!(v.len(), 16);
    assert_eq!(v[0].color, [20, 47, 84, 255]);
    assert_eq!(v[4].color, [255, 246, 213, 255]);
    assert_eq!(v[8].color, [12, 10, 14, 128]);
    assert_eq!(v[12].color, [240, 230, 220, 128]);
    drop(ready);
    let reads = fonts.read_stats();
    let rasters = fonts.rasterizations;
    {
        let _ready = cache
            .encode_frame(&mut fonts, 960, 544, |f| {
                NativeUi::new(f).story_glyph("月", (10, 100), (24, 4), (240, 230, 220), 1, 255)
            })
            .unwrap();
    }
    assert_eq!(fonts.read_stats(), reads);
    assert_eq!(fonts.rasterizations, rasters);
    drop(cache);
    drop(fonts);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn clear_ignores_clip_but_restores_it_and_rounded_panels_keep_existing_geometry() {
    let (root, mut fonts) = fixture();
    let mut cache = TextCache::new(Upload::default(), 128, 1).unwrap();
    let ready = cache
        .encode_frame(&mut fonts, 960, 544, |f| {
            let mut ui = NativeUi::new(f);
            ui.clip(Some(Rect {
                x: 10,
                y: 20,
                w: 3,
                h: 4,
            }))?;
            ui.clear((4, 5, 6))?;
            ui.rect(0, 0, 100, 100, (1, 2, 3, 255))?;
            ui.clip(None)?;
            ui.rounded(
                Rect {
                    x: 30,
                    y: 30,
                    w: 100,
                    h: 40,
                },
                8,
                (19, 41, 68, 255),
            )?;
            Ok(())
        })
        .unwrap();
    let v = ready.commands().vertices();
    assert_eq!((v[0].x, v[0].y, v[3].x, v[3].y), (0.0, 0.0, 960.0, 544.0));
    assert_eq!(
        ready.commands().batches()[0].blend,
        blueglass_native::render2d::Blend::Replace
    );
    assert_eq!((v[4].x, v[4].y, v[7].x, v[7].y), (10.0, 20.0, 13.0, 24.0));
    assert!(ready.commands().vertices().len() > 8);
    drop(ready);
    drop(cache);
    drop(fonts);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn negative_line_width_draws_backwards_like_sdl_instead_of_poisoning_the_frame() {
    let (root, mut fonts) = fixture();
    let mut cache = TextCache::new(Upload::default(), 128, 1).unwrap();
    let ready = cache
        .encode_frame(&mut fonts, 960, 544, |f| {
            NativeUi::new(f).line(10, 20, -3, (1, 2, 3, 255))
        })
        .unwrap();
    let v = ready.commands().vertices();
    assert_eq!(v.len(), 4);
    assert_eq!((v[0].x, v[1].x, v[0].y, v[2].y), (7.0, 11.0, 20.0, 21.0));
    drop(ready);
    drop(cache);
    drop(fonts);
    std::fs::remove_dir_all(root).unwrap();
}
