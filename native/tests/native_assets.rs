#![cfg(feature = "native-assets")]
use blueglass_native::{
    native_assets::{Atlas, AtlasError, GlyphKey, Png},
    pak::Data,
};
use std::io::{Read, Seek, SeekFrom};
fn temp() -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!(
        "oldtsik-native-assets-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    root
}
fn pack(root: &std::path::Path) {
    let rows = [
        ("font.bin", b"abcdef".as_slice()),
        ("other.bin", b"1234".as_slice()),
    ];
    let index_len: usize = rows.iter().map(|(n, _)| 18 + n.len()).sum();
    let mut out = b"TSIPAK01".to_vec();
    out.extend((rows.len() as u32).to_le_bytes());
    out.extend((index_len as u32).to_le_bytes());
    let mut offset = 16 + index_len as u64;
    for (name, data) in rows {
        out.extend(offset.to_le_bytes());
        out.extend((data.len() as u64).to_le_bytes());
        out.extend((name.len() as u16).to_le_bytes());
        out.extend(name.as_bytes());
        offset += data.len() as u64;
    }
    for (_, data) in rows {
        out.extend(data);
    }
    std::fs::write(root.join(blueglass_native::pak::NAME), out).unwrap();
}
#[test]
fn bounded_seekable_pak_streams_are_independent_and_never_read_neighbours() {
    let root = temp();
    pack(&root);
    let data = Data::open(&root).unwrap();
    let mut a = data.stream("font.bin").unwrap();
    let mut b = data.stream("font.bin").unwrap();
    let mut text = String::new();
    a.read_to_string(&mut text).unwrap();
    assert_eq!(text, "abcdef");
    assert_eq!(a.seek(SeekFrom::End(-2)).unwrap(), 4);
    let mut tail = Vec::new();
    a.read_to_end(&mut tail).unwrap();
    assert_eq!(tail, b"ef");
    assert!(a.seek(SeekFrom::Start(7)).is_err());
    assert_eq!(a.stream_position().unwrap(), 6);
    assert!(a.seek(SeekFrom::End(i64::MIN)).is_err());
    assert_eq!(b.seek(SeekFrom::Current(2)).unwrap(), 2);
    let mut bytes = [0; 2];
    b.read_exact(&mut bytes).unwrap();
    assert_eq!(&bytes, b"cd");
    assert!(data.stream("../font.bin").is_err());
    drop(a);
    drop(b);
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn png_decoding_is_bounded_and_corrupt_inputs_fail() {
    let png = include_bytes!("fixtures/native-pixel.png");
    let im = Png::decode(png).unwrap();
    assert_eq!((im.width, im.height), (2, 2));
    assert_eq!(
        im.rgba,
        [255, 0, 0, 255, 0, 255, 0, 128, 0, 0, 255, 255, 255, 255, 255, 0]
    );
    assert!(Png::decode(&png[..24]).is_err());
    assert!(Png::decode(b"not a png").is_err());
    let mut corrupt = png.to_vec();
    corrupt[50] ^= 255;
    assert!(Png::decode(&corrupt).is_err());
}
#[test]
fn atlas_keeps_entries_stable_separates_sizes_and_never_overwrites_live_glyphs() {
    let mut a = Atlas::new(16, 2).unwrap();
    let k = GlyphKey {
        face: 4,
        size: 24,
        outline: 0,
        ch: '月',
    };
    let first = a.insert(k, 4, 4, &[200; 16], 1, 20, 24).unwrap();
    assert_eq!(first.page, 0);
    assert_eq!((first.x, first.y), (1, 1));
    assert_eq!(a.pages(), 1);
    assert_eq!(a.get(k), Some(first));
    assert_eq!(a.missing_uploads().len(), 1);
    a.mark_uploaded(0).unwrap();
    assert!(a.missing_uploads().is_empty());
    let next = a
        .insert(GlyphKey { size: 28, ..k }, 4, 4, &[100; 16], 1, 23, 28)
        .unwrap();
    assert_ne!(next, first);
    assert_eq!(a.alpha_pixel(first.page, first.x - 1, first.y), Some(0));
    for n in 0..30 {
        let key = GlyphKey {
            ch: char::from_u32(0x4e00 + n).unwrap(),
            ..k
        };
        let _ = a.insert(key, 6, 6, &[255; 36], 0, 6, 7);
    }
    assert!(a.pages() <= 2);
    assert_eq!(a.get(k), Some(first));
    assert_eq!(a.alpha_pixel(first.page, first.x, first.y), Some(200));
    assert_eq!(
        a.insert(GlyphKey { ch: '外', ..k }, 17, 1, &[255; 17], 0, 1, 17),
        Err(AtlasError::Oversized)
    );
    assert_eq!(
        a.insert(GlyphKey { ch: '坏', ..k }, 2, 2, &[0; 3], 0, 2, 2),
        Err(AtlasError::InvalidBitmap)
    );
}
#[test]
fn empty_glyphs_preserve_metrics_without_allocating_a_page() {
    let mut atlas = Atlas::new(32, 2).unwrap();
    let key = GlyphKey {
        face: 4,
        size: 24,
        outline: 0,
        ch: ' ',
    };
    let g = atlas.insert(key, 0, 0, &[], 0, 0, 8).unwrap();
    assert_eq!(g.advance, 8);
    assert_eq!(atlas.pages(), 0);
    assert_eq!(atlas.get(key), Some(g));
    assert!(Atlas::new(3, 2).is_err());
    assert!(Atlas::new(512, 9).is_err());
}

#[test]
fn freetype_stream_raster_and_fallback_cache_are_real_and_bounded() {
    use blueglass_native::native_assets::{Font, Fonts};
    let root = temp();
    std::fs::create_dir(root.join("fonts")).unwrap();
    for name in [
        "jinling-bold.ttf",
        "jinling-fine.ttf",
        "jinwen-title-alt.ttf",
    ] {
        std::fs::write(
            root.join("fonts").join(name),
            include_bytes!("fixtures/native-geometry.ttf"),
        )
        .unwrap();
    }
    std::fs::write(root.join("fonts/broken.ttf"), b"not a font").unwrap();
    let data = Data::open(&root).unwrap();
    assert!(Font::load(&data, "fonts/broken.ttf").is_err());
    let mut face = Font::load(&data, "fonts/jinling-bold.ttf").unwrap();
    assert!(face.has('月'));
    assert!(!face.has('姬'));
    let metrics = face.metrics(24).unwrap();
    assert!(metrics.ascent > 0 && metrics.descent < 0);
    let normal = face.glyph(24, '月', 0).unwrap();
    let outline = face.glyph(24, '月', 1).unwrap();
    assert!(normal.width > 0 && normal.height > 0);
    assert!(normal.alpha.iter().any(|&a| a > 0));
    assert!(outline.width >= normal.width && outline.height >= normal.height);
    assert_eq!(outline.advance, normal.advance);
    assert!(face.glyph(7, '月', 0).is_err());
    assert!(face.glyph(24, '月', 5).is_err());
    let mut fonts = Fonts::new(data.clone());
    assert_eq!(fonts.ui_face(0), 4);
    assert_eq!(fonts.ui_face(7), 7);
    let mut atlas = Atlas::new(128, 2).unwrap();
    let first = fonts.prepare(&mut atlas, "A 月V", 4, 24, 2).unwrap();
    assert_eq!(first.glyphs.len(), 4);
    let before = fonts.read_stats();
    let count = fonts.rasterizations;
    let second = fonts.prepare(&mut atlas, "A 月V", 4, 24, 2).unwrap();
    assert_eq!(first.metrics.width, second.metrics.width);
    assert_eq!(fonts.read_stats(), before);
    assert_eq!(fonts.rasterizations, count);
    let no_gap = fonts.prepare(&mut atlas, "A 月V", 4, 24, 0).unwrap();
    assert_eq!(first.metrics.width - no_gap.metrics.width, 6);
    assert!(fonts.prepare(&mut atlas, "bad\nrun", 4, 24, 0).is_err());
    drop(fonts);
    drop(face);
    drop(data);
    std::fs::remove_dir_all(root).unwrap();
}

#[derive(Default)]
struct Uploads {
    creates: usize,
    patches: usize,
    fail: bool,
}
impl blueglass_native::native_assets::TextureUpload for Uploads {
    type Texture = blueglass_native::render2d::TextureId;
    fn create(&mut self, side: u32, rgba: &[u8]) -> Result<Self::Texture, String> {
        assert_eq!(rgba.len(), (side * side * 4) as usize);
        if self.fail {
            return Err("injected upload failure".into());
        }
        self.creates += 1;
        Ok(blueglass_native::render2d::TextureId(self.creates as u32))
    }
    fn update(
        &mut self,
        _: &mut Self::Texture,
        rect: blueglass_native::native_assets::Dirty,
        rgba: &[u8],
    ) -> Result<(), String> {
        assert_eq!(rgba.len(), (rect.width * rect.height * 4) as usize);
        if self.fail {
            return Err("injected patch failure".into());
        }
        self.patches += 1;
        Ok(())
    }
    fn id(texture: &Self::Texture) -> blueglass_native::render2d::TextureId {
        *texture
    }
}
#[test]
fn text_cache_uploads_only_dirty_glyphs_and_preserves_baseline_and_painter_order() {
    use blueglass_native::{
        native_assets::{Fonts, TextCache, TextStyle},
        render2d::{Color, Encoder},
    };
    let root = temp();
    std::fs::create_dir(root.join("fonts")).unwrap();
    std::fs::write(
        root.join("fonts/jinling-bold.ttf"),
        include_bytes!("fixtures/native-geometry.ttf"),
    )
    .unwrap();
    let mut fonts = Fonts::new(Data::open(&root).unwrap());
    let mut cache = TextCache::new(Uploads::default(), 128, 2).unwrap();
    let mut frame = Encoder::new(960, 544).unwrap();
    let style = TextStyle {
        face: 4,
        size: 24,
        tracking: 2,
        color: Color::WHITE,
        outline: Some((1, Color::rgba(0, 0, 0, 255))),
    };
    let metrics = cache
        .draw(&mut fonts, &mut frame, "AV", (10.0, 80.0), style)
        .unwrap();
    assert!(metrics.width > 0);
    assert_eq!(cache.uploader().creates, 1);
    assert_eq!(cache.uploader().patches, 0);
    assert_eq!(frame.vertices().len(), 16);
    assert_eq!(frame.vertices()[0].color, [0, 0, 0, 255]);
    assert_eq!(frame.vertices()[8].color, [255; 4]);
    let fill = fonts
        .prepare(&mut Atlas::new(128, 1).unwrap(), "AV", 4, 24, 2)
        .unwrap();
    assert_eq!(
        frame.vertices()[8].x,
        10.0 + fill.glyphs[0].slot.left as f32
    );
    assert_eq!(frame.vertices()[8].y, 80.0 - fill.glyphs[0].slot.top as f32);
    assert_eq!(frame.batches().len(), 1);
    let reads = fonts.read_stats();
    let rasters = fonts.rasterizations;
    frame.clear_commands();
    cache
        .draw(&mut fonts, &mut frame, "AV", (10.0, 80.0), style)
        .unwrap();
    assert_eq!(fonts.read_stats(), reads);
    assert_eq!(fonts.rasterizations, rasters);
    assert_eq!(cache.uploader().creates, 1);
    assert_eq!(cache.uploader().patches, 0);
    cache.uploader_mut().fail = true;
    frame.clear_commands();
    assert!(cache
        .draw(&mut fonts, &mut frame, "A 月", (10.0, 80.0), style)
        .is_err());
    assert!(frame.vertices().is_empty());
    cache.uploader_mut().fail = false;
    cache
        .draw(&mut fonts, &mut frame, "A 月", (10.0, 80.0), style)
        .unwrap();
    assert_eq!(cache.uploader().patches, 1);
    frame.clear_commands();
    for _ in 0..blueglass_native::render2d::MAX_QUADS - 1 {
        frame
            .fill(
                blueglass_native::render2d::Rect::new(1.0, 1.0, 2.0, 2.0),
                Color::WHITE,
                blueglass_native::render2d::Blend::Alpha,
            )
            .unwrap();
    }
    let before = frame.vertices().len();
    let batch = frame.batches()[0];
    assert!(cache
        .draw(&mut fonts, &mut frame, "AV", (10.0, 80.0), style)
        .is_err());
    assert_eq!(frame.vertices().len(), before);
    assert_eq!(frame.batches()[0], batch);
    assert!(cache
        .draw(&mut fonts, &mut frame, "A", (f32::NAN, 80.0), style)
        .is_err());
    drop(cache);
    drop(fonts);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_missing_primary_font_uses_a_readable_fallback_even_for_empty_runs() {
    use blueglass_native::native_assets::Fonts;
    let root = temp();
    std::fs::create_dir(root.join("fonts")).unwrap();
    std::fs::write(
        root.join("fonts/jinwen-title-alt.ttf"),
        include_bytes!("fixtures/native-geometry.ttf"),
    )
    .unwrap();
    let mut fonts = Fonts::new(Data::open(&root).unwrap());
    let mut atlas = Atlas::new(128, 1).unwrap();
    let text = fonts.prepare(&mut atlas, "月", 6, 24, 0).unwrap();
    assert_eq!(text.glyphs[0].face, 7);
    assert!(fonts.prepare(&mut atlas, "", 6, 24, 0).is_ok());
    assert!(fonts.prepare(&mut atlas, "", 99, 24, 0).is_err());
    drop(fonts);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn fallback_is_per_character_and_oversized_png_headers_are_rejected_before_output_allocation() {
    use blueglass_native::native_assets::Fonts;
    let root = temp();
    std::fs::create_dir(root.join("fonts")).unwrap();
    std::fs::write(
        root.join("fonts/jinling-bold.ttf"),
        include_bytes!("fixtures/native-latin.ttf"),
    )
    .unwrap();
    std::fs::write(
        root.join("fonts/jinling-fine.ttf"),
        include_bytes!("fixtures/native-geometry.ttf"),
    )
    .unwrap();
    let mut fonts = Fonts::new(Data::open(&root).unwrap());
    let mut atlas = Atlas::new(128, 2).unwrap();
    let run = fonts.prepare(&mut atlas, "A月V", 4, 24, 0).unwrap();
    assert_eq!(
        run.glyphs.iter().map(|g| g.face).collect::<Vec<_>>(),
        [4, 5, 4]
    );
    drop(fonts);
    std::fs::remove_dir_all(root).unwrap();
    for (w, h) in [(4097u32, 1u32), (4096, 4096)] {
        let mut png = include_bytes!("fixtures/native-pixel.png").to_vec();
        png[16..20].copy_from_slice(&w.to_be_bytes());
        png[20..24].copy_from_slice(&h.to_be_bytes());
        let mut crc = !0u32;
        for b in &png[12..29] {
            crc ^= *b as u32;
            for _ in 0..8 {
                crc = (crc >> 1) ^ if crc & 1 == 1 { 0xedb88320 } else { 0 };
            }
        }
        png[29..33].copy_from_slice(&(!crc).to_be_bytes());
        assert!(Png::decode(&png).unwrap_err().contains("budget"));
    }
}

#[test]
#[ignore = "requires BG_NATIVE_ASSET_ROOT pointing to local user-provided data; never writes it"]
fn local_player_assets_decode_and_keep_title_and_body_faces_distinct() {
    use blueglass_native::native_assets::Fonts;
    let root = std::env::var("BG_NATIVE_ASSET_ROOT").expect("BG_NATIVE_ASSET_ROOT");
    let data = Data::open(std::path::Path::new(&root)).unwrap();
    let image = Png::load(&data, "gui/title.png").unwrap();
    assert!(image.width > 0 && image.height > 0);
    let mut fonts = Fonts::new(data);
    let title = fonts.ui_face(7);
    let body = fonts.ui_face(0);
    assert!([6, 7].contains(&title));
    assert_eq!(body, 4);
    let mut atlas = Atlas::new(512, 4).unwrap();
    for face in [title, body] {
        for size in [18, 24, 32, 48] {
            let run = fonts
                .prepare(
                    &mut atlas,
                    "月姬 物语开始 选项设置 音乐鉴赏 AV",
                    face,
                    size,
                    1,
                )
                .unwrap();
            assert!(run.metrics.width > 0);
            assert!(run.metrics.ink_bottom > run.metrics.ink_top);
            for g in &run.glyphs {
                fonts.glyph(&mut atlas, g.face, size, g.ch, 1).unwrap();
            }
        }
    }
    let reads = fonts.read_stats();
    let count = fonts.rasterizations;
    for face in [title, body] {
        for size in [18, 24, 32, 48] {
            fonts
                .prepare(
                    &mut atlas,
                    "月姬 物语开始 选项设置 音乐鉴赏 AV",
                    face,
                    size,
                    1,
                )
                .unwrap();
        }
    }
    assert_eq!(reads, fonts.read_stats());
    assert_eq!(count, fonts.rasterizations);
    println!("LOCAL READ-ONLY ASSET AUDIT: title_face={title} body_face={body}, image={}x{}, pages={}, rasterizations={count}, font_reads={reads:?}",image.width,image.height,atlas.pages());
}

#[test]
fn native_png_encode_roundtrips_rgba_and_rejects_invalid_buffers() {
    let png = Png::decode(include_bytes!("fixtures/native-pixel.png")).unwrap();
    let bytes = png.encode().unwrap();
    let decoded = Png::decode(&bytes).unwrap();
    assert_eq!(
        (decoded.width, decoded.height, decoded.rgba),
        (png.width, png.height, png.rgba)
    );
    assert!(Png {
        width: 0,
        height: 1,
        rgba: vec![]
    }
    .encode()
    .is_err());
    assert!(Png {
        width: 2,
        height: 2,
        rgba: vec![0; 15]
    }
    .encode()
    .is_err());
}

#[test]
fn font_stream_small_reads_hit_a_bounded_window_instead_of_seeking_each_callback() {
    use blueglass_native::native_assets::Font;
    let root = temp();
    std::fs::write(
        root.join("font.ttf"),
        include_bytes!("fixtures/native-geometry.ttf"),
    )
    .unwrap();
    let data = Data::open(&root).unwrap();
    let mut font = Font::load(&data, "font.ttf").unwrap();
    for _ in 0..5 {
        let _ = font.has('A');
        font.glyph(24, 'A', 0).unwrap();
        font.glyph(24, '月', 0).unwrap();
    }
    let stats = font.stats();
    assert!(stats.calls > 20);
    assert!(
        stats.io_reads <= 2,
        "small font should be served from bounded window, not many seeks: {stats:?}"
    );
    assert!(stats.cache_hits > 20);
    drop(font);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn repeated_font_size_metrics_do_not_reset_freetype_face() {
    use blueglass_native::native_assets::Font;
    let root = temp();
    std::fs::write(
        root.join("font.ttf"),
        include_bytes!("fixtures/native-geometry.ttf"),
    )
    .unwrap();
    let data = Data::open(&root).unwrap();
    let mut font = Font::load(&data, "font.ttf").unwrap();
    let original = font.metrics(24).unwrap();
    let before = font.stats();
    for _ in 0..30 {
        assert_eq!(font.metrics(24).unwrap(), original);
    }
    assert_eq!(
        font.stats(),
        before,
        "same-size metrics should not repeat FreeType size setup reads"
    );
    font.metrics(32).unwrap();
    assert_eq!(font.metrics(24).unwrap(), original);
    drop(font);
    std::fs::remove_dir_all(root).unwrap();
}
