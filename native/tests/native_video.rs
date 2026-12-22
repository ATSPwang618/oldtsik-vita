#![cfg(feature = "native-frontend")]
#[path = "support/native_raster.rs"]
#[allow(dead_code)]
mod native_raster;
#[cfg(feature = "native-video")]
#[path = "support/native_system.rs"]
#[allow(dead_code)]
mod native_system;
#[cfg(feature = "native-video")]
#[path = "support/native_services.rs"]
mod service;
mod support;
use blueglass_native::{
    native_assets::{
        Fonts, ImageCache, LiveReplay, MappedFrame, PaintOp, PaintTape, Painter, TextCache,
    },
    pak::Data,
    ui::Rect,
    ui_motion::{Frame, Style},
};
#[repr(align(64))]
#[derive(Clone)]
struct Bytes([u8; 64]);
#[test]
fn video_is_painted_inside_ui_snapshot_after_clear_before_buttons_not_directly_on_screen() {
    let root = support::fresh_saves("native-video-empty");
    let data = Data::open(&root).unwrap();
    let raster = native_raster::Raster::default();
    let painter = Painter::new(
        Fonts::new(data.clone()),
        TextCache::new(raster.clone(), 128, 2).unwrap(),
        ImageCache::new(data, raster.clone(), 2 * 1024 * 1024).unwrap(),
    );
    let mut graphics = LiveReplay::new(painter, raster.clone());
    let mut memory = vec![Bytes([128; 64]); 960 * 544 * 3 / 2 / 64];
    for chunk in memory.iter_mut().take(960 * 544 / 64) {
        chunk.0.fill(235);
    }
    let frame =
        unsafe { MappedFrame::from_raw(memory.as_ptr().cast(), 960, 544, 960 * 544 * 3 / 2, 11) }
            .unwrap();
    graphics.stage_video(&frame).unwrap();
    assert!(graphics.video_ready());
    let mut tape = PaintTape::default();
    for op in [
        PaintOp::UiBegin {
            changed: true,
            modal: false,
        },
        PaintOp::Clear((255, 0, 0)),
        PaintOp::Video,
        PaintOp::Rect(
            Rect {
                x: 0,
                y: 0,
                w: 20,
                h: 20,
            },
            (0, 0, 255, 255),
        ),
        PaintOp::UiEnd {
            frame: Frame {
                changed: true,
                alpha: 255,
                offset: 0,
                style: Style::Dissolve,
            },
            artwork: None,
        },
    ] {
        tape.push(op).unwrap();
    }
    graphics
        .submit(&tape, blueglass_native::native_assets::Submission::Frame)
        .unwrap();
    graphics
        .submit(
            &PaintTape::default(),
            blueglass_native::native_assets::Submission::Present,
        )
        .unwrap();
    let mut expected = [255, 255, 255, 255].repeat(960 * 544);
    for y in 0..20 {
        for x in 0..20 {
            expected[(y * 960 + x) * 4..(y * 960 + x) * 4 + 4].copy_from_slice(&[0, 0, 255, 255]);
        }
    }
    assert_eq!(raster.compare(&expected).0, 0);
    graphics.clear_video();
    assert!(!graphics.video_ready());
    assert!(graphics
        .submit(&tape, blueglass_native::native_assets::Submission::Frame)
        .is_err());
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn mapped_frame_rejects_wrong_size_alignment_and_padding_geometry() {
    let bytes = vec![Bytes([128; 64]); 960 * 544 * 3 / 2 / 64];
    let p = bytes.as_ptr().cast::<u8>();
    assert!(unsafe { MappedFrame::from_raw(p.add(1), 960, 544, 960 * 544 * 3 / 2, 0) }.is_err());
    assert!(unsafe { MappedFrame::from_raw(p, 960, 543, 960 * 544 * 3 / 2, 0) }.is_err());
    assert!(unsafe { MappedFrame::from_raw(p, 960, 544, 1, 0) }.is_err());
}

#[cfg(feature = "native-video")]
#[test]
fn title_player_retains_cached_frame_switches_variant_and_closes_once_without_replaying_decode() {
    use blueglass_native::{
        native_audio::Video,
        native_video::{Player, TitleVideo},
    };
    use std::{cell::Cell, rc::Rc};
    struct Fake {
        memory: Vec<Bytes>,
        first: bool,
        closed: Rc<Cell<usize>>,
    }
    impl Player for Fake {
        fn next(&mut self) -> Result<Option<MappedFrame<'_>>, String> {
            if !self.first {
                return Ok(None);
            }
            self.first = false;
            unsafe {
                MappedFrame::from_raw(self.memory.as_ptr().cast(), 960, 544, 960 * 544 * 3 / 2, 1)
            }
            .map(Some)
        }
        fn close(&mut self) -> Result<(), String> {
            self.closed.set(self.closed.get() + 1);
            Ok(())
        }
    }
    let opened = Rc::new(Cell::new(0));
    let closed = Rc::new(Cell::new(0));
    let (a, b) = (opened.clone(), closed.clone());
    let mut movie = TitleVideo::new(move |_| {
        a.set(a.get() + 1);
        Ok(Some(Box::new(Fake {
            memory: vec![Bytes([128; 64]); 960 * 544 * 3 / 2 / 64],
            first: true,
            closed: b.clone(),
        })))
    });
    let root = support::fresh_saves("native-video-player");
    let data = Data::open(&root).unwrap();
    let raster = native_raster::Raster::default();
    let painter = Painter::new(
        Fonts::new(data.clone()),
        TextCache::new(raster.clone(), 128, 2).unwrap(),
        ImageCache::new(data, raster.clone(), 2 * 1024 * 1024).unwrap(),
    );
    let mut graphics = LiveReplay::new(painter, raster);
    assert!(movie.frame(0, &mut graphics).unwrap());
    assert!(movie.frame(0, &mut graphics).unwrap());
    assert_eq!(opened.get(), 1);
    assert_eq!(closed.get(), 0);
    assert!(movie.frame(1, &mut graphics).unwrap());
    assert_eq!(opened.get(), 2);
    assert_eq!(closed.get(), 1);
    movie.stop().unwrap();
    movie.stop().unwrap();
    assert_eq!(closed.get(), 2);
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(feature = "native-video")]
#[test]
#[ignore = "actual App with CPU video-device/player fixtures and real native audio; isolated saves, not Vita decoder playback"]
fn actual_app_title_queues_video_inside_ui_and_stops_it_on_page_change() {
    use blueglass_native::{
        app::App,
        native_audio::{Audio, NativeMultimedia, Output},
        native_video::{Player, TitleVideo},
        platform::{runtime::NativeServices, Media},
        ui::Page,
    };
    use std::{cell::Cell, rc::Rc};

    struct Sink;
    impl Output for Sink {
        fn write(&mut self, _: &[i16]) -> Result<(), String> {
            std::thread::sleep(std::time::Duration::from_millis(1));
            Ok(())
        }
    }
    struct Fake {
        memory: Vec<Bytes>,
        first: bool,
        closed: Rc<Cell<usize>>,
    }
    impl Player for Fake {
        fn next(&mut self) -> Result<Option<MappedFrame<'_>>, String> {
            if !self.first {
                return Ok(None);
            }
            self.first = false;
            unsafe {
                MappedFrame::from_raw(self.memory.as_ptr().cast(), 960, 544, 960 * 544 * 3 / 2, 1)
            }
            .map(Some)
        }
        fn close(&mut self) -> Result<(), String> {
            self.closed.set(self.closed.get() + 1);
            Ok(())
        }
    }
    let root = std::env::var_os("BG_NATIVE_ASSET_ROOT")
        .map(std::path::PathBuf::from)
        .unwrap();
    let saves = support::fresh_saves("actual-native-video-app");
    let close = Rc::new(Cell::new(0));
    let closed = close.clone();
    let save_root = saves.clone();
    let mut app = App::open_with_media(root, saves, false, move |data| {
        let raster = native_raster::Raster::default();
        let painter = Painter::new(
            Fonts::new(data.clone()),
            TextCache::new(raster.clone(), 512, 4)?,
            ImageCache::new(data.clone(), raster.clone(), 12 * 1024 * 1024)?
                .with_auxiliary_roots(None, Some(&save_root))?,
        );
        let video = TitleVideo::new(move |_| {
            let mut memory = vec![Bytes([128; 64]); 960 * 544 * 3 / 2 / 64];
            for chunk in memory.iter_mut().take(960 * 544 / 64) {
                chunk.0.fill(235);
            }
            Ok(Some(Box::new(Fake {
                memory,
                first: true,
                closed: closed.clone(),
            })))
        });
        let audio = Audio::start(data.clone(), || Ok(Box::new(Sink)))?;
        let services = NativeServices::open(
            native_system::TestSystem::default(),
            NativeMultimedia::new(audio, video),
        )?;
        Ok(Media::from_native(
            LiveReplay::new(painter, raster),
            services,
        ))
    })
    .unwrap();
    app.preferences.motion = true;
    for now in [1000, 1040] {
        app.render_at(now).unwrap();
        app.media.present();
        app.media.check_error().unwrap();
        let shot = app.saves.join("video.png");
        app.media.screenshot(shot.to_str().unwrap()).unwrap();
        let pixels =
            blueglass_native::native_assets::Png::decode(&std::fs::read(shot).unwrap()).unwrap();
        assert_eq!(
            &pixels.rgba[..4],
            &[255, 255, 255, 255],
            "video must not be erased by deferred clear/UI capture"
        );
    }
    assert_eq!(close.get(), 0);
    app.ui.reset(Page::Settings);
    app.render_at(2000).unwrap();
    app.media.present();
    app.media.check_error().unwrap();
    assert_eq!(close.get(), 1);
    println!("ACTUAL APP native title Video paint retained inside UI across cached frames; settings stops player exactly once PASS (CPU player/device fixtures)");
    let saves = app.saves.clone();
    app.shutdown().unwrap();
    drop(app);
    std::fs::remove_dir_all(saves).unwrap();
}

#[cfg(feature = "native-video")]
#[test]
fn native_startup_validates_data_before_creating_services_or_saves() {
    let root = support::fresh_saves("native-startup-missing");
    let saves = root.join("must-not-create");
    let mut called = false;
    let result = blueglass_native::startup::open_with_media(
        root.join("missing"),
        saves.clone(),
        false,
        |_| {
            called = true;
            Err("factory should not be called".into())
        },
    );
    assert!(result.is_err());
    assert!(!called);
    assert!(!saves.exists());
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(feature = "native-video")]
#[test]
fn movie_close_failure_is_sticky_and_does_not_reopen_retained_decoder_owner() {
    use blueglass_native::{
        native_audio::Video,
        native_video::{Player, TitleVideo},
    };
    use std::{cell::Cell, rc::Rc};
    struct Bad;
    impl Player for Bad {
        fn next(&mut self) -> Result<Option<MappedFrame<'_>>, String> {
            Ok(None)
        }
        fn close(&mut self) -> Result<(), String> {
            Err("decoder close failed".into())
        }
    }
    let opens = Rc::new(Cell::new(0));
    let count = opens.clone();
    let mut movie = TitleVideo::new(move |_| {
        count.set(count.get() + 1);
        Ok(Some(Box::new(Bad)))
    });
    let root = support::fresh_saves("native-video-failed-close");
    let data = Data::open(&root).unwrap();
    let raster = native_raster::Raster::default();
    let painter = Painter::new(
        Fonts::new(data.clone()),
        TextCache::new(raster.clone(), 128, 2).unwrap(),
        ImageCache::new(data, raster.clone(), 2 * 1024 * 1024).unwrap(),
    );
    let mut graphics = LiveReplay::new(painter, raster);
    assert!(!movie.frame(0, &mut graphics).unwrap());
    assert!(movie.stop().is_err());
    assert!(movie.check_error().is_err());
    assert!(movie.frame(1, &mut graphics).is_err());
    assert_eq!(opens.get(), 1);
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(feature = "native-video")]
#[test]
fn native_recovery_screen_renders_its_bitmap_text_without_game_data_fonts_or_saves() {
    use blueglass_native::{
        platform::Media,
        startup::{DiagnosticMedia, Report},
    };
    let root = support::fresh_saves("native-recovery-empty");
    let data = Data::open(&root).unwrap();
    let raster = native_raster::Raster::default();
    let painter = Painter::new(
        Fonts::new(data.clone()),
        TextCache::new(raster.clone(), 128, 2).unwrap(),
        ImageCache::new(data, raster.clone(), 2 * 1024 * 1024).unwrap(),
    );
    let media = Media::from_native(
        LiveReplay::new(painter, raster.clone()),
        service::TestServices,
    );
    let diagnostic = DiagnosticMedia::with_media(media);
    diagnostic
        .render_once(
            &Report {
                details: vec![
                    "Missing: story.json".into(),
                    "Missing: Tsukihime-classic.pak".into(),
                ],
            },
            &root,
        )
        .unwrap();
    let difference = raster.compare(&[6, 18, 47, 255].repeat(960 * 544));
    assert!(
        difference.1 > 10000,
        "native diagnostic must visibly render without fonts"
    );
    assert!(!root.join("saves").exists());
    drop(diagnostic);
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(feature = "native-video")]
#[test]
fn optional_video_runtime_failure_warns_and_uses_old_static_path_without_retry_churn() {
    use blueglass_native::{
        native_audio::Video,
        native_video::{FallbackTitleVideo, Player, TitleVideo},
    };
    use std::{cell::Cell, rc::Rc};
    struct Fault;
    impl Player for Fault {
        fn next(&mut self) -> Result<Option<MappedFrame<'_>>, String> {
            Err("decoder cannot return frame".into())
        }
        fn close(&mut self) -> Result<(), String> {
            Ok(())
        }
    }
    let opens = Rc::new(Cell::new(0));
    let observe = opens.clone();
    let mut video = FallbackTitleVideo::new(TitleVideo::new(move |_| {
        observe.set(observe.get() + 1);
        Ok(Some(Box::new(Fault)))
    }));
    let root = support::fresh_saves("video-fallback");
    let data = Data::open(&root).unwrap();
    let raster = native_raster::Raster::default();
    let painter = Painter::new(
        Fonts::new(data.clone()),
        TextCache::new(raster.clone(), 128, 2).unwrap(),
        ImageCache::new(data, raster.clone(), 2 * 1024 * 1024).unwrap(),
    );
    let mut graphics = LiveReplay::new(painter, raster);
    for _ in 0..3 {
        assert!(!video.frame(0, &mut graphics).unwrap());
        video.check_error().unwrap();
    }
    assert_eq!(opens.get(), 1);
    assert!(video
        .last_warning()
        .unwrap()
        .contains("decoder cannot return frame"));
    assert!(!graphics.video_ready());
    assert!(!video.frame(1, &mut graphics).unwrap());
    assert_eq!(opens.get(), 2);
    assert!(video.frame(2, &mut graphics).is_err());
    video.stop().unwrap();
    std::fs::remove_dir_all(root).unwrap();
}
