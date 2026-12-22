#![cfg(feature = "native-assets")]
use blueglass_native::{
    native_assets::{Dirty, Fonts, TextCache, TextStyle, TextureUpload},
    pak::Data,
    render2d::{Blend, Color, Encoder, Error, Rect, TextureId},
};
use std::{cell::RefCell, rc::Rc};
#[derive(Default)]
struct Counts {
    creates: usize,
    updates: usize,
    fail: bool,
}
#[derive(Clone, Default)]
struct Upload(Rc<RefCell<Counts>>);
impl TextureUpload for Upload {
    type Texture = TextureId;
    fn create(&mut self, side: u32, rgba: &[u8]) -> Result<TextureId, String> {
        assert_eq!(rgba.len(), (side * side * 4) as usize);
        let mut n = self.0.borrow_mut();
        if n.fail {
            return Err("upload failed".into());
        }
        n.creates += 1;
        Ok(TextureId(n.creates as u32))
    }
    fn update(&mut self, _: &mut TextureId, r: Dirty, rgba: &[u8]) -> Result<(), String> {
        assert_eq!(rgba.len(), (r.width * r.height * 4) as usize);
        let mut n = self.0.borrow_mut();
        if n.fail {
            return Err("patch failed".into());
        }
        n.updates += 1;
        Ok(())
    }
    fn id(t: &TextureId) -> TextureId {
        *t
    }
}
fn fixture() -> (std::path::PathBuf, Fonts) {
    let root = std::env::temp_dir().join(format!(
        "oldtsik-text-frames-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(root.join("fonts")).unwrap();
    std::fs::write(
        root.join("fonts/jinling-bold.ttf"),
        include_bytes!("fixtures/native-geometry.ttf"),
    )
    .unwrap();
    let fonts = Fonts::new(Data::open(&root).unwrap());
    (root, fonts)
}
fn style(size: u16) -> TextStyle {
    TextStyle {
        face: 4,
        size,
        tracking: 0,
        color: Color::WHITE,
        outline: None,
    }
}
#[test]
fn hundreds_of_frames_recycle_only_between_complete_command_buffers() {
    let (root, mut fonts) = fixture();
    let upload = Upload::default();
    let counts = upload.0.clone();
    let mut cache = TextCache::new(upload, 32, 1).unwrap();
    for tick in 0..300 {
        let ready = cache
            .encode_frame(&mut fonts, 960, 544, |f| {
                f.geometry(|e| e.fill(Rect::new(1.0, 1.0, 5.0, 5.0), Color::WHITE, Blend::Alpha))?;
                f.text("A", (10.0, 60.0), style(12 + tick % 16))?;
                Ok(())
            })
            .unwrap();
        assert_eq!(ready.commands().vertices().len(), 8);
        assert_eq!(ready.commands().batches().len(), 2);
        assert!(ready.statistics().pages <= 1);
        assert!(ready.statistics().entries <= 8192);
        if tick == 299 {
            assert!(ready.statistics().recycles > 10);
        }
    }
    assert_eq!(counts.borrow().creates, 1);
    assert!(counts.borrow().updates > 10);
    let before = fonts.read_stats();
    let rasters = fonts.rasterizations;
    {
        let _ready = cache
            .encode_frame(&mut fonts, 960, 544, |f| {
                f.text("A", (10.0, 60.0), style(12 + 299 % 16))?;
                Ok(())
            })
            .unwrap();
    }
    assert_eq!(fonts.read_stats(), before);
    assert_eq!(fonts.rasterizations, rasters);
    drop(cache);
    drop(fonts);
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn oversized_visible_set_retries_once_and_never_returns_a_partial_frame() {
    let (root, mut fonts) = fixture();
    let mut cache = TextCache::new(Upload::default(), 16, 1).unwrap();
    {
        let ready = cache
            .encode_frame(&mut fonts, 960, 544, |f| {
                f.text("A", (10.0, 60.0), style(12))?;
                Ok(())
            })
            .unwrap();
        assert_eq!(ready.commands().vertices().len(), 4);
    }
    let mut attempts = 0;
    let result = cache.encode_frame(&mut fonts, 960, 544, |f| {
        attempts += 1;
        f.text("AV", (10.0, 60.0), style(12))?;
        Ok(())
    });
    assert!(result.is_err());
    drop(result);
    assert_eq!(attempts, 2);
    let ready = cache
        .encode_frame(&mut fonts, 960, 544, |f| {
            f.text("V", (10.0, 60.0), style(12))?;
            Ok(())
        })
        .unwrap();
    assert_eq!(ready.commands().vertices().len(), 4);
    assert!(ready.statistics().recycles >= 2);
    drop(ready);
    drop(cache);
    drop(fonts);
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn failed_upload_or_swallowed_geometry_error_cannot_publish_commands() {
    let (root, mut fonts) = fixture();
    let upload = Upload::default();
    let counts = upload.0.clone();
    counts.borrow_mut().fail = true;
    let mut cache = TextCache::new(upload, 32, 1).unwrap();
    let mut attempts = 0;
    let result = cache.encode_frame(&mut fonts, 960, 544, |f| {
        attempts += 1;
        let _ = f.text("A", (10.0, 60.0), style(12));
        Ok(())
    });
    assert!(result.is_err());
    drop(result);
    assert_eq!(attempts, 1);
    counts.borrow_mut().fail = false;
    let result = cache.encode_frame(&mut fonts, 960, 544, |f| {
        f.text("A", (10.0, 60.0), style(12))?;
        let _ = f.geometry(|e| {
            e.fill(
                Rect::new(f32::NAN, 1.0, 3.0, 4.0),
                Color::WHITE,
                Blend::Alpha,
            )
        });
        Ok(())
    });
    assert!(result.is_err());
    drop(result);
    {
        let ready = cache
            .encode_frame(&mut fonts, 960, 544, |f| {
                f.text("A", (10.0, 60.0), style(12))?;
                Ok(())
            })
            .unwrap();
        assert_eq!(ready.statistics().recycles, 0);
    }
    drop(cache);
    drop(fonts);
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn command_capacity_error_does_not_recycle_or_replay() {
    let (root, mut fonts) = fixture();
    let mut cache = TextCache::new(Upload::default(), 32, 1).unwrap();
    let mut attempts = 0;
    let result = cache.encode_frame(&mut fonts, 960, 544, |f| {
        attempts += 1;
        f.geometry(|e: &mut Encoder| {
            for _ in 0..blueglass_native::render2d::MAX_QUADS {
                e.fill(Rect::new(1.0, 1.0, 2.0, 2.0), Color::WHITE, Blend::Alpha)?;
            }
            Ok::<_, Error>(())
        })?;
        f.text("A", (10.0, 60.0), style(12))?;
        Ok(())
    });
    assert!(result.is_err());
    drop(result);
    assert_eq!(attempts, 1);
    {
        let ready = cache
            .encode_frame(&mut fonts, 960, 544, |f| {
                f.text("A", (10.0, 60.0), style(12))?;
                Ok(())
            })
            .unwrap();
        assert_eq!(ready.statistics().recycles, 0);
    }
    drop(cache);
    drop(fonts);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn caches_cannot_mix_unscoped_commands_with_recycling() {
    let (root, mut fonts) = fixture();
    let mut cache = TextCache::new(Upload::default(), 32, 1).unwrap();
    let mut old = Encoder::new(960, 544).unwrap();
    cache
        .draw(&mut fonts, &mut old, "A", (10.0, 60.0), style(12))
        .unwrap();
    assert!(cache
        .encode_frame(&mut fonts, 960, 544, |_| Ok(()))
        .is_err());
    assert_eq!(old.vertices().len(), 4);
    let mut scoped = TextCache::new(Upload::default(), 32, 1).unwrap();
    {
        let _ready = scoped
            .encode_frame(&mut fonts, 960, 544, |f| {
                f.text("A", (10.0, 60.0), style(12))?;
                Ok(())
            })
            .unwrap();
    }
    assert!(scoped
        .draw(&mut fonts, &mut old, "A", (10.0, 60.0), style(12))
        .is_err());
    drop(cache);
    drop(scoped);
    drop(fonts);
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn a_replayed_frame_rebuilds_geometry_and_does_not_duplicate_old_commands() {
    let (root, mut fonts) = fixture();
    let mut cache = TextCache::new(Upload::default(), 16, 1).unwrap();
    {
        let _ready = cache
            .encode_frame(&mut fonts, 960, 544, |f| {
                f.text("A", (10.0, 60.0), style(12))?;
                Ok(())
            })
            .unwrap();
    }
    let mut attempts = 0;
    let ready = cache
        .encode_frame(&mut fonts, 960, 544, |f| {
            attempts += 1;
            f.geometry(|e| {
                e.fill(
                    Rect::new(5.0, 6.0, 3.0, 4.0),
                    Color::rgba(1, 2, 3, 4),
                    Blend::Alpha,
                )
            })?;
            f.text("V", (10.0, 60.0), style(12))?;
            Ok(())
        })
        .unwrap();
    assert_eq!(attempts, 2);
    assert_eq!(ready.commands().vertices().len(), 8);
    assert_eq!(ready.commands().vertices()[0].color, [1, 2, 3, 4]);
    assert_eq!(ready.statistics().recycles, 1);
    drop(ready);
    drop(cache);
    drop(fonts);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "requires BG_NATIVE_ASSET_ROOT; reads only user-provided assets, no device/GPU test"]
fn local_jinling_and_jinwen_pressure_stays_bounded_across_recycles() {
    let root = std::env::var("BG_NATIVE_ASSET_ROOT").expect("BG_NATIVE_ASSET_ROOT");
    let mut fonts = Fonts::new(Data::open(std::path::Path::new(&root)).unwrap());
    let title = fonts.ui_face(7);
    let body = fonts.ui_face(0);
    assert!([6, 7].contains(&title));
    assert_eq!(body, 4);
    let upload = Upload::default();
    let counts = upload.0.clone();
    let mut cache = TextCache::new(upload, 128, 3).unwrap();
    let chars: Vec<char> =
        "月光静静地落在窗边物语开始继续选项设置绘画鉴赏音乐关于项目标题阅读保存返回"
            .chars()
            .collect();
    let mut final_stats = None;
    for tick in 0..240 {
        let caption: String = (0..12).map(|i| chars[(tick + i) % chars.len()]).collect();
        let ready = cache
            .encode_frame(&mut fonts, 960, 544, |f| {
                f.text(
                    "月姬",
                    (40.0, 70.0),
                    TextStyle {
                        face: title,
                        size: 28,
                        outline: Some((1, Color::rgba(0, 0, 0, 128))),
                        ..style(28)
                    },
                )?;
                f.text(
                    &caption,
                    (40.0, 140.0),
                    TextStyle {
                        face: body,
                        size: 18 + (tick % 5) as u16 * 2,
                        ..style(24)
                    },
                )?;
                Ok(())
            })
            .unwrap();
        assert!(ready.statistics().pages <= 3);
        assert!(ready.statistics().entries <= 8192);
        final_stats = Some(ready.statistics());
    }
    let stats = final_stats.unwrap();
    assert!(stats.recycles > 0);
    assert!(counts.borrow().creates <= 3);
    println!("LOCAL CPU FRAME PRESSURE: frames=240, title_face={title} body_face={body}, {stats:?}, texture_creates={} texture_patches={} rasterizations={} font_reads={:?}",counts.borrow().creates,counts.borrow().updates,fonts.rasterizations,fonts.read_stats());
}

#[test]
fn failed_patch_after_recycle_keeps_dirty_pixels_retryable_and_reuses_commands() {
    let (root, mut fonts) = fixture();
    let upload = Upload::default();
    let counts = upload.0.clone();
    let mut cache = TextCache::new(upload, 16, 1).unwrap();
    let commands_address;
    {
        let ready = cache
            .encode_frame(&mut fonts, 960, 544, |f| {
                f.text("A", (10.0, 60.0), style(12))?;
                Ok(())
            })
            .unwrap();
        commands_address = ready.commands().vertices().as_ptr() as usize;
    }
    counts.borrow_mut().fail = true;
    let mut attempts = 0;
    let failed = cache.encode_frame(&mut fonts, 960, 544, |f| {
        attempts += 1;
        f.text("V", (10.0, 60.0), style(12))?;
        Ok(())
    });
    assert!(failed.is_err());
    drop(failed);
    assert_eq!(attempts, 2);
    assert_eq!(counts.borrow().creates, 1);
    counts.borrow_mut().fail = false;
    let reads = fonts.read_stats();
    let rasters = fonts.rasterizations;
    let ready = cache
        .encode_frame(&mut fonts, 960, 544, |f| {
            f.text("V", (10.0, 60.0), style(12))?;
            Ok(())
        })
        .unwrap();
    assert_eq!(ready.commands().vertices().len(), 4);
    assert_eq!(ready.statistics().recycles, 1);
    assert_eq!(
        ready.commands().vertices().as_ptr() as usize,
        commands_address
    );
    assert_eq!(counts.borrow().creates, 1);
    assert_eq!(counts.borrow().updates, 1);
    assert_eq!(fonts.read_stats(), reads);
    assert_eq!(fonts.rasterizations, rasters);
    drop(ready);
    drop(cache);
    drop(fonts);
    std::fs::remove_dir_all(root).unwrap();
}
