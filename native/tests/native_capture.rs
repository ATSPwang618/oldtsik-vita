#![cfg(all(feature = "media", feature = "native-assets"))]
use blueglass_native::{
    native_assets::{
        Dirty, Fonts, ImageCache, ImageUpload, PaintOp, Painter, PresentDevice, SceneDevice,
        TextCache, TextureUpload, UiReplay,
    },
    pak::Data,
    platform::Media,
    render2d::{Color, Encoder, TextureId},
};
use std::{cell::RefCell, rc::Rc};
#[derive(Clone, Default)]
struct Device(Rc<RefCell<(u32, usize)>>);
impl TextureUpload for Device {
    type Texture = TextureId;
    fn create(&mut self, _: u32, _: &[u8]) -> Result<TextureId, String> {
        let mut n = self.0.borrow_mut();
        n.0 += 1;
        Ok(TextureId(n.0))
    }
    fn update(&mut self, _: &mut TextureId, _: Dirty, _: &[u8]) -> Result<(), String> {
        Ok(())
    }
    fn id(t: &TextureId) -> TextureId {
        *t
    }
}
impl ImageUpload for Device {
    type Texture = TextureId;
    fn upload(&mut self, _: u32, _: u32, _: &[u8]) -> Result<TextureId, String> {
        let mut n = self.0.borrow_mut();
        n.0 += 1;
        Ok(TextureId(n.0))
    }
    fn id(t: &TextureId) -> TextureId {
        *t
    }
}
impl SceneDevice for Device {
    type Target = TextureId;
    fn target(&self) -> Result<TextureId, String> {
        let mut n = self.0.borrow_mut();
        n.0 += 1;
        Ok(TextureId(n.0))
    }
    fn id(t: &TextureId) -> TextureId {
        *t
    }
    fn draw(&self, e: &Encoder, _: Option<&TextureId>, _: Color) -> Result<(), String> {
        assert!(!e.vertices().is_empty());
        self.0.borrow_mut().1 += 1;
        Ok(())
    }
}
impl PresentDevice for Device {
    fn present(&self) -> Result<(), String> {
        self.0.borrow_mut().1 += 1;
        Ok(())
    }
}
fn fixture() -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("oldtsik-media-capture-{}", std::process::id()));
    std::fs::create_dir_all(p.join("fonts")).unwrap();
    for f in [
        "body.ttf",
        "heading.ttf",
        "jinling-bold.ttf",
        "jinling-fine.ttf",
        "jinwen-title-alt.ttf",
    ] {
        std::fs::write(
            p.join("fonts").join(f),
            include_bytes!("fixtures/native-geometry.ttf"),
        )
        .unwrap();
    }
    p
}
#[test]
fn real_media_calls_record_owned_pure_commands_and_replay_without_running_the_app_again() {
    std::env::set_var("SDL_VIDEODRIVER", "dummy");
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let root = fixture();
    let media = Media::new(root.to_str().unwrap()).unwrap();
    let mut calls = 0;
    let tape = media
        .capture_paint(|| {
            calls += 1;
            assert!(media.ui_begin(false, false));
            media.clear((6, 22, 76));
            media.rect(10, 20, 40, 24, (19, 41, 68, 255));
            media.text("AV", 12, 22, 24, 0, (255, 255, 255));
            assert!(media.width("AV", 24, 0) > 0);
            media.test_ui_end_frame(blueglass_native::ui_motion::Frame {
                changed: false,
                alpha: 255,
                offset: 0,
                style: blueglass_native::ui_motion::Style::Dissolve,
            });
            Ok(())
        })
        .unwrap();
    assert_eq!(calls, 1);
    assert!(tape
        .operations()
        .iter()
        .any(|o| matches!(o, PaintOp::Text { .. })));
    assert!(tape.bytes() > 0);
    assert!(tape
        .operations()
        .iter()
        .any(|o| matches!(o, PaintOp::Width { .. })));
    let device = Device::default();
    let stats = device.0.clone();
    let data = Data::open(&root).unwrap();
    let painter = Painter::new(
        Fonts::new(data.clone()),
        TextCache::new(device.clone(), 128, 2).unwrap(),
        ImageCache::new(data, device.clone(), 8192).unwrap(),
    );
    let mut replay = UiReplay::new(painter, device);
    replay.render(&tape).unwrap();
    replay.render(&tape).unwrap();
    assert_eq!(calls, 1);
    assert!(stats.borrow().1 >= 4);
    assert!(media
        .capture_paint(|| {
            assert!(media.capture_paint(|| Ok(())).is_err());
            Err("draw failed".into())
        })
        .is_err());
    assert!(media.capture_paint(|| Ok(())).is_ok());
    let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = media.capture_paint(|| panic!("capture unwind test"));
    }));
    assert!(panic.is_err());
    assert!(media.capture_paint(|| Ok(())).is_ok());
    let mut corrupt = blueglass_native::native_assets::PaintTape::default();
    corrupt
        .push(PaintOp::Width {
            text: "AV".into(),
            size: 24,
            face: 0,
            story: false,
            value: 9999,
        })
        .unwrap();
    assert!(replay
        .render(&corrupt)
        .unwrap_err()
        .contains("width mismatch"));
    let mut budget = blueglass_native::native_assets::PaintTape::default();
    let huge = PaintOp::Text {
        text: "A".repeat(4 * 1024 * 1024),
        x: 0,
        y: 0,
        size: 24,
        face: 0,
        color: (255, 255, 255),
    };
    assert!(budget.push(huge).is_err());
    assert!(budget.push(PaintOp::Clear((0, 0, 0))).is_err());
    assert!(replay.render(&budget).is_err());

    let mut retained = blueglass_native::native_assets::PaintTape::default();
    let reserved = String::with_capacity(8 * 1024 * 1024);
    assert!(
        retained
            .push(PaintOp::Text {
                text: reserved,
                x: 0,
                y: 0,
                size: 24,
                face: 0,
                color: (255, 255, 255)
            })
            .is_err(),
        "empty strings with oversized retained allocation exceed tape budget"
    );
    let mut malformed = blueglass_native::native_assets::PaintTape::default();
    malformed.push(PaintOp::Clear((0, 0, 0))).unwrap();
    malformed.push(PaintOp::Present).unwrap();
    malformed.push(PaintOp::TransitionNew).unwrap();
    let before = stats.borrow().1;
    assert!(replay.render_sequence(&malformed).is_err());
    assert_eq!(
        stats.borrow().1,
        before,
        "structural validation must precede any screen/target submission"
    );
    let mut trailing = blueglass_native::native_assets::PaintTape::default();
    for op in [
        PaintOp::Clear((0, 0, 0)),
        PaintOp::Present,
        PaintOp::Filter(None, (255, 255, 255)),
    ] {
        trailing.push(op).unwrap();
    }
    let before = stats.borrow().1;
    assert!(replay.render_sequence(&trailing).is_err());
    assert_eq!(
        stats.borrow().1,
        before,
        "trailing metadata rejected before submit"
    );
    let sequence = media
        .capture_paint(|| {
            media.transition_begin()?;
            media.clear((10, 20, 30));
            media.text("A", 10, 20, 24, 0, (255, 255, 255));
            media.transition_new();
            media.clear((30, 20, 10));
            media.text("V", 10, 20, 24, 0, (255, 255, 255));
            media.transition_frame(0.0);
            media.present();
            media.transition_frame(0.5);
            media.present();
            media.transition_frame(1.0);
            media.present();
            media.transition_end();
            Ok(())
        })
        .unwrap();
    let seq_stats = replay.render_sequence(&sequence).unwrap();
    assert_eq!(
        (seq_stats.captures, seq_stats.frames, seq_stats.presents),
        (2, 3, 3)
    );
    let metadata = media
        .capture_paint(|| {
            media.transition_begin()?;
            media.clear((1, 2, 3));
            media.transition_new();
            media.clear((3, 2, 1));
            media.transition_frame(0.2);
            media.present();
            media.filter(None, (255, 255, 255));
            media.width("A", 24, 0);
            media.transition_frame(0.8);
            media.present();
            media.transition_end();
            Ok(())
        })
        .unwrap();
    let meta = replay.render_sequence(&metadata).unwrap();
    assert_eq!(
        meta.captures, 2,
        "metadata never recaptures or clears scene targets"
    );
    drop(replay);
    drop(media);
    std::fs::remove_dir_all(root).unwrap();
}
