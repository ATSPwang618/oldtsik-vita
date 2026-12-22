#![cfg(feature = "native-assets")]
use blueglass_native::{
    native_assets::{
        Dirty, Fonts, ImageCache, ImageFilter, ImageUpload, Painter, TextCache, TextureUpload,
    },
    pak::Data,
    render2d::TextureId,
    ui::Rect,
};
use std::{cell::RefCell, rc::Rc};
#[derive(Default)]
struct State {
    next: u32,
    uploads: usize,
}
#[derive(Clone, Default)]
struct Upload(Rc<RefCell<State>>);
impl TextureUpload for Upload {
    type Texture = TextureId;
    fn create(&mut self, _: u32, _: &[u8]) -> Result<TextureId, String> {
        let mut s = self.0.borrow_mut();
        s.next += 1;
        s.uploads += 1;
        Ok(TextureId(s.next))
    }
    fn update(&mut self, _: &mut TextureId, _: Dirty, _: &[u8]) -> Result<(), String> {
        self.0.borrow_mut().uploads += 1;
        Ok(())
    }
    fn id(t: &TextureId) -> TextureId {
        *t
    }
}
impl ImageUpload for Upload {
    type Texture = TextureId;
    fn upload(&mut self, _: u32, _: u32, _: &[u8]) -> Result<TextureId, String> {
        let mut s = self.0.borrow_mut();
        s.next += 1;
        s.uploads += 1;
        Ok(TextureId(s.next))
    }
    fn id(t: &TextureId) -> TextureId {
        *t
    }
}
fn setup() -> (
    std::path::PathBuf,
    Painter<Upload, Upload>,
    Rc<RefCell<State>>,
) {
    let root = std::env::temp_dir().join(format!(
        "oldtsik-paint-{}-{}",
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
    std::fs::write(
        root.join("a.png"),
        include_bytes!("fixtures/native-pixel.png"),
    )
    .unwrap();
    let data = Data::open(&root).unwrap();
    let upload = Upload::default();
    let state = upload.0.clone();
    let painter = Painter::new(
        Fonts::new(data.clone()),
        TextCache::new(upload.clone(), 128, 2).unwrap(),
        ImageCache::new(data, upload, 8192).unwrap(),
    );
    (root, painter, state)
}
#[test]
fn frame_retains_images_and_text_and_warm_frames_do_not_upload() {
    let (root, mut painter, state) = setup();
    for _ in 0..2 {
        let ready = painter
            .encode_frame(960, 544, |p| {
                p.ui().clear((0, 0, 0))?;
                p.image(
                    "a.png",
                    Rect {
                        x: 10,
                        y: 20,
                        w: 8,
                        h: 8,
                    },
                    255,
                    0,
                )?;
                p.ui().text("AV", 20, 50, 24, 0, (255, 255, 255))?;
                Ok(())
            })
            .unwrap();
        assert_eq!(ready.images().pinned, 1);
        assert_eq!(ready.images().uploads, 1);
        assert_eq!(ready.commands().vertices().len(), 16);
    }
    assert_eq!(state.borrow().uploads, 2);
    drop(painter);
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn ignored_image_failure_is_latched_and_filter_state_is_transactional() {
    let (root, mut painter, _) = setup();
    let failed = painter.encode_frame(960, 544, |p| {
        p.filter(ImageFilter {
            ambient: [128; 3],
            mono: None,
        });
        let _ = p.image(
            "missing.png",
            Rect {
                x: 0,
                y: 0,
                w: 1,
                h: 1,
            },
            255,
            0,
        );
        Ok(())
    });
    assert!(failed.is_err());
    drop(failed);
    {
        let ready = painter
            .encode_frame(960, 544, |p| {
                p.image(
                    "a.png",
                    Rect {
                        x: 0,
                        y: 0,
                        w: 8,
                        h: 8,
                    },
                    255,
                    0,
                )?;
                Ok(())
            })
            .unwrap();
        assert_eq!(ready.images().entries, 1);
    }
    {
        let ready = painter
            .encode_frame(960, 544, |p| {
                p.filter(ImageFilter {
                    ambient: [128; 3],
                    mono: None,
                });
                p.stage_image(
                    "a.png",
                    Rect {
                        x: 0,
                        y: 0,
                        w: 8,
                        h: 8,
                    },
                    0,
                )?;
                Ok(())
            })
            .unwrap();
        assert_eq!(ready.images().entries, 2);
    }
    {
        let ready = painter
            .encode_frame(960, 544, |p| {
                p.image(
                    "a.png",
                    Rect {
                        x: 0,
                        y: 0,
                        w: 8,
                        h: 8,
                    },
                    255,
                    0,
                )?;
                Ok(())
            })
            .unwrap();
        assert_eq!(ready.images().entries, 2);
        assert_eq!(ready.images().uploads, 2);
    }
    drop(painter);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn original_footer_icons_and_reading_resources_use_texture_regions() {
    let (root, old, _) = setup();
    drop(old);
    // Generated resources need a representative image budget, not setup's 8KiB.
    let data = Data::open(&root).unwrap();
    let upload = Upload::default();
    let mut painter = Painter::new(
        Fonts::new(data.clone()),
        TextCache::new(upload.clone(), 128, 1).unwrap(),
        ImageCache::new(data, upload, 256 * 1024).unwrap(),
    );
    let ready = painter
        .encode_frame(960, 544, |p| {
            assert!(p.button_icon(2, 100, 500)?);
            assert!(!p.button_icon(9, 100, 500)?);
            p.reading_veil(180)?;
            p.record(700, 250, 64)?;
            assert!(!p.wait_cursor(
                Rect {
                    x: 10,
                    y: 10,
                    w: 14,
                    h: 13
                },
                56,
                false
            )?);
            Ok(())
        })
        .unwrap();
    let v = ready.commands().vertices();
    assert_eq!(v.len(), 12);
    assert_eq!(
        (v[0].x, v[0].y, v[3].x, v[3].y),
        (76.0, 500.0, 124.0, 524.0)
    );
    assert_eq!((v[4].x, v[4].y, v[7].x, v[7].y), (0.0, 0.0, 960.0, 544.0));
    assert_eq!(v[4].color[3], 180);
    assert_eq!(
        (v[8].x, v[8].y, v[11].x, v[11].y),
        (636.0, 186.0, 764.0, 314.0)
    );
    assert_eq!(ready.images().uploads, 3);
    drop(ready);
    drop(painter);
    std::fs::remove_dir_all(root).unwrap();
}
