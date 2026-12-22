#![cfg(feature = "native-frontend")]
#[path = "support/native_raster.rs"]
#[allow(dead_code)]
mod native_raster;
#[path = "support/native_services.rs"]
mod native_services;
#[path = "support/native_system.rs"]
mod native_system;
mod support;
use blueglass_native::native_assets::{
    Fonts, ImageCache, LiveReplay, PaintOp, PaintTape, Painter, Submission, TextCache,
};
use blueglass_native::pak::Data;

fn replay() -> (
    LiveReplay<native_raster::Raster, native_raster::Raster, native_raster::Raster>,
    native_raster::Raster,
) {
    let root = std::env::temp_dir().join(format!("native-frontend-empty-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let data = Data::open(&root).unwrap();
    let device = native_raster::Raster::default();
    let painter = Painter::new(
        Fonts::new(data.clone()),
        TextCache::new(device.clone(), 128, 2).unwrap(),
        ImageCache::new(data, device.clone(), 2 * 1024 * 1024).unwrap(),
    );
    (LiveReplay::new(painter, device.clone()), device)
}
fn solid(color: (i32, i32, i32)) -> PaintTape {
    let mut tape = PaintTape::default();
    tape.push(PaintOp::Clear(color)).unwrap();
    tape
}
#[test]
fn native_live_transition_retains_snapshots_between_separate_submissions() {
    let (mut live, raster) = replay();
    live.submit(&solid((160, 20, 30)), Submission::Old).unwrap();
    live.submit(&solid((20, 60, 200)), Submission::New).unwrap();
    live.submit(&PaintTape::default(), Submission::Dissolve(0.5))
        .unwrap();
    live.submit(&PaintTape::default(), Submission::Present)
        .unwrap();
    assert!(raster.compare(&[90, 40, 115, 255].repeat(960 * 544)).0 <= 1);
    live.submit(&PaintTape::default(), Submission::Dissolve(1.0))
        .unwrap();
    live.submit(&PaintTape::default(), Submission::Present)
        .unwrap();
    assert_eq!(raster.compare(&[20, 60, 200, 255].repeat(960 * 544)).0, 0);
    live.submit(&PaintTape::default(), Submission::End).unwrap();
    assert!(live
        .submit(&PaintTape::default(), Submission::Dissolve(0.5))
        .is_err());
}
#[test]
fn native_live_rejects_invalid_boundary_before_drawing() {
    let (mut live, _) = replay();
    assert!(live.submit(&solid((100, 0, 0)), Submission::New).is_err());
    assert!(live
        .submit(&PaintTape::default(), Submission::Present)
        .is_err());
    live.submit(&solid((12, 34, 56)), Submission::Frame)
        .unwrap();
    assert!(live
        .submit(&solid((255, 0, 0)), Submission::Present)
        .is_err());
    live.submit(&PaintTape::default(), Submission::Present)
        .unwrap();
}

#[test]
fn live_composition_accepts_flash_overlay_without_erasing_scene() {
    let (mut live, raster) = replay();
    live.submit(&solid((20, 40, 60)), Submission::Old).unwrap();
    live.submit(&solid((20, 40, 60)), Submission::New).unwrap();
    live.submit(&PaintTape::default(), Submission::Dissolve(1.0))
        .unwrap();
    let mut overlay = PaintTape::default();
    overlay
        .push(PaintOp::Rect(
            blueglass_native::ui::Rect {
                x: 0,
                y: 0,
                w: 480,
                h: 544,
            },
            (220, 20, 10, 255),
        ))
        .unwrap();
    live.submit(&overlay, Submission::Overlay).unwrap();
    live.submit(&PaintTape::default(), Submission::Present)
        .unwrap();
    let mut expected = vec![];
    for _ in 0..544 {
        expected.extend_from_slice(&[220, 20, 10, 255].repeat(480));
        expected.extend_from_slice(&[20, 40, 60, 255].repeat(480));
    }
    assert_eq!(raster.compare(&expected).0, 0);
}

#[test]
fn actual_native_media_submits_geometry_and_atomic_screenshot() {
    use blueglass_native::platform::Media;
    let (live, raster) = replay();
    let media = Media::from_native(live, native_services::TestServices);
    media.clear((23, 45, 67));
    media.present();
    media.check_error().unwrap();
    assert_eq!(raster.compare(&[23, 45, 67, 255].repeat(960 * 544)).0, 0);
    let saves = support::fresh_saves("native-media-readback");
    let shot = saves.join("slot-001.png");
    media.screenshot(shot.to_str().unwrap()).unwrap();
    let png = blueglass_native::native_assets::Png::decode(&std::fs::read(shot).unwrap()).unwrap();
    assert_eq!(raster.compare(&png.rgba).0, 0);
}
#[test]
fn native_media_latches_measurement_failure_instead_of_publishing_partial_frame() {
    let (live, _) = replay();
    let media = blueglass_native::platform::Media::from_native(live, native_services::TestServices);
    media.width("No fonts in fixture", 20, 0);
    assert!(media.check_error().is_err());
    media.clear((23, 45, 67));
    media.present();
    assert!(media.check_error().is_err());
}
#[test]
#[ignore = "read-only player pack; actual App with native graphics and explicit host-only test platform services"]
fn actual_app_renders_all_pages_without_sdl_initialization_or_paint_capture() {
    use blueglass_native::{app::App, platform::Media, ui::Page};
    let root = std::env::var_os("BG_NATIVE_ASSET_ROOT")
        .map(std::path::PathBuf::from)
        .expect("BG_NATIVE_ASSET_ROOT");
    let saves = std::env::var_os("BG_NATIVE_APP_SAVES")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| support::fresh_saves("actual-native-app"));
    std::fs::create_dir_all(&saves).unwrap();
    let raster = native_raster::Raster::default();
    let view = raster.clone();
    let io = native_system::TestSystem::default();
    let input = io.clone();
    let mut app = App::open_with_media(root, saves.clone(), false, |data| {
        let painter = Painter::new(
            Fonts::new(data.clone()),
            TextCache::new(raster.clone(), 512, 4)?,
            ImageCache::new(data.clone(), raster.clone(), 12 * 1024 * 1024)?
                .with_auxiliary_roots(None, Some(&saves))?,
        );
        Ok(Media::from_native(
            LiveReplay::new(painter, raster),
            blueglass_native::platform::runtime::NativeServices::open(
                io,
                native_services::TestServices,
            )?,
        ))
    })
    .unwrap();
    app.preferences.motion = false;
    for (index, page) in [
        Page::Title,
        Page::Reading,
        Page::Pause,
        Page::Extras,
        Page::Settings,
        Page::Save,
        Page::Load,
        Page::Chart,
        Page::ChartDetail,
        Page::Gallery,
        Page::Viewer,
        Page::Music,
        Page::History,
        Page::Affection,
        Page::Help,
        Page::About,
        Page::Data,
        Page::Confirm,
    ]
    .into_iter()
    .enumerate()
    {
        app.ui.reset(page);
        let pc = app.vm.state.pc;
        app.render_at(1000 + index as u32 * 1000)
            .unwrap_or_else(|e| panic!("{page:?}: {e}"));
        app.media.present();
        app.media.check_error().unwrap();
        assert_eq!(pc, app.vm.state.pc, "paint advanced VM");
        let png = saves.join(format!("native-{page:?}.png"));
        app.media.screenshot(png.to_str().unwrap()).unwrap();
        compare_reference(&view, &format!("{page:?}"));
        println!(
            "ACTUAL NATIVE APP {page:?} drawn without SDL, stats={:?}",
            app.media.stats()
        );
    }
    app.vm.state.page = vec![
        "月光静静地落在窗边。AVWA".into(),
        "金陵正文与旧文字。".into(),
    ];
    app.vm.state.stage = blueglass_native::vm::Stage {
        kind: "solid".into(),
        name: "#183048".into(),
        ..Default::default()
    };
    app.ui.reset(Page::Reading);
    app.render_at(30000).unwrap();
    app.media.present();
    app.media.check_error().unwrap();
    compare_reference(&view, "reading-populated");
    app.vm.state.stage.kind = "bg".into();
    app.vm.state.stage.name = "bg_01a".into();
    for aspect in 0..3 {
        app.preferences.aspect = aspect;
        app.render_at(30500 + aspect as u32).unwrap();
        app.media.present();
        app.media.check_error().unwrap();
        compare_reference(&view, &format!("reading-aspect-{aspect}"));
    }
    app.vm.state.stage.kind = "solid".into();
    app.vm.state.stage.name = "#183048".into();
    for tab in 0..blueglass_native::ui::SETTINGS_TAB_COUNT {
        app.ui.reset(Page::Settings);
        app.ui.tab = tab;
        app.render_at(31000 + tab as u32 * 1000).unwrap();
        app.media.present();
        app.media.check_error().unwrap();
        compare_reference(&view, &format!("settings-{tab}"));
    }
    app.ui.reset(Page::Save);
    app.ui.focus = 0;
    app.input(blueglass_native::ui::Input::Confirm).unwrap();
    assert!(saves.join("slot-001.png").is_file());
    app.ui.reset(Page::Save);
    app.render_at(42000).unwrap();
    app.media.present();
    app.media.check_error().unwrap();
    app.vm.global.vars.insert(
        "persistent.unlock_all_routes".into(),
        blueglass_native::ir::Value::Bool(true),
    );
    app.ui.reset(Page::Gallery);
    app.ui.tab = 1;
    app.ui.focus = 0;
    app.render_at(45000).unwrap();
    app.media.present();
    app.media.check_error().unwrap();
    app.input(blueglass_native::ui::Input::Confirm).unwrap();
    assert_eq!(app.ui.page, Page::Viewer);
    app.render_at(46000).unwrap();
    app.media.present();
    app.media.check_error().unwrap();
    app.preferences.motion = true;
    for (page, now) in [
        (Page::Title, 60000),
        (Page::Settings, 61000),
        (Page::Settings, 61080),
        (Page::Settings, 61300),
        (Page::Pause, 62000),
        (Page::Confirm, 62100),
        (Page::Confirm, 62180),
    ] {
        app.ui.reset(page);
        let pc = app.vm.state.pc;
        app.render_at(now).unwrap();
        app.media.present();
        app.media.check_error().unwrap();
        assert_eq!(app.vm.state.pc, pc);
        compare_reference(&view, &format!("motion-{page:?}-{now}"));
    }
    // Actual App polls the real native input mapper, not injected action codes.
    use blueglass_native::platform::runtime::RawSample;
    app.ui.reset(Page::Reading);
    app.ui.open(Page::Pause);
    app.ui.open(Page::Settings);
    app.ui.tab = 3;
    let before = (app.story_language(), app.preferences.english);
    for touch_count in [1, 0] {
        input.push(RawSample {
            touch_count,
            touch_x: 420,
            touch_y: 440,
            now_ms: 69000,
            ..Default::default()
        });
        app.poll().unwrap();
    }
    assert_eq!(app.ui.focus, 0);
    assert_eq!(app.status, "請返回標題後切換語言");
    assert_eq!((app.story_language(), app.preferences.english), before);
    // A font change submits one notice before the next preview. Spacing controls
    // and reapplying the current font must not flash an extra frame.
    app.ui.tab = 4;
    app.preferences.font = 3; // Start this check on Jinling Bold regardless of prior test settings.
    let initial = view.presents();
    let pc = app.vm.state.pc;
    for touch_count in [1, 0] {
        input.push(RawSample {
            touch_count,
            touch_x: 420,
            touch_y: 440,
            now_ms: 69100,
            ..Default::default()
        });
        app.poll().unwrap();
    }
    assert_eq!(app.preferences.font, 4);
    assert_eq!(view.presents(), initial + 1, "touch font change");
    app.ui.focus = 5;
    app.input(blueglass_native::ui::Input::Confirm).unwrap();
    assert_eq!(app.preferences.font, 3);
    assert_eq!(view.presents(), initial + 2, "recommended font");
    for index in [5, 0, 2, 3] {
        app.ui.focus = index;
        app.input(blueglass_native::ui::Input::Right).unwrap();
    }
    assert_eq!(view.presents(), initial + 2);
    assert_eq!(app.vm.state.pc, pc);

    app.ui.reset(Page::Title);
    for (now, focus) in [(70000, 1), (70001, 1), (70349, 1), (70350, 2)] {
        input.push(RawSample {
            buttons: 0x20,
            now_ms: now,
            ..Default::default()
        });
        app.poll().unwrap();
        assert_eq!(app.ui.focus, focus);
    }
    input.push(RawSample {
        lifecycle: 15,
        buttons: 0x4000,
        now_ms: 70400,
        ..Default::default()
    });
    app.poll().unwrap();
    assert!(app.suspended());
    let pc = app.vm.state.pc;
    app.update().unwrap();
    assert_eq!(app.vm.state.pc, pc);
    input.push(RawSample {
        lifecycle: 16,
        now_ms: 70401,
        ..Default::default()
    });
    app.poll().unwrap();
    assert!(!app.suspended());
    input.push(RawSample {
        buttons: 0x4000,
        now_ms: 70402,
        ..Default::default()
    });
    app.poll().unwrap();
    assert_eq!(
        app.ui.page,
        Page::Title,
        "resume confirm may not activate a menu"
    );
    input.push(RawSample {
        now_ms: 70403,
        ..Default::default()
    });
    app.poll().unwrap();
    input.fail();
    assert!(app
        .poll()
        .unwrap_err()
        .contains("Synthetic controller read failed"));
    println!("ACTUAL NATIVE APP raw button/repeat, suspend/resume held-confirm quarantine and IO failure propagation: PASS (host mock syscalls)");
    drop(app);
    std::fs::remove_dir_all(&saves).unwrap();
}
fn compare_reference(view: &native_raster::Raster, key: &str) {
    if let Some(reference) = std::env::var_os("BG_NATIVE_APP_REFERENCE") {
        let expected = blueglass_native::native_assets::Png::decode(
            &std::fs::read(std::path::PathBuf::from(reference).join(format!("{key}.png"))).unwrap(),
        )
        .unwrap();
        let delta = view.compare(&expected.rgba);
        println!("ACTUAL NATIVE PIXELS {key}: {delta:?}");
        assert_eq!(delta.1, 0, "{key}: {:?}", view.differences(&expected.rgba));
    }
}

#[test]
fn native_save_screenshot_flushes_unpresented_story_paint_not_previous_menu() {
    let (live, raster) = replay();
    let media = blueglass_native::platform::Media::from_native(live, native_services::TestServices);
    media.clear((100, 0, 0));
    media.present();
    media.clear((0, 80, 160));
    let saves = support::fresh_saves("native-unpresented-thumbnail");
    let path = saves.join("slot-001.png");
    media.screenshot(path.to_str().unwrap()).unwrap();
    let png = blueglass_native::native_assets::Png::decode(&std::fs::read(path).unwrap()).unwrap();
    assert!(
        png.rgba
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| *p == [0, 80, 160, 255]),
        "screenshot must depict pending story, not previous menu"
    );
    assert_eq!(raster.compare(&png.rgba).0, 0);
    media.present();
    media.check_error().unwrap();
}

#[test]
fn actual_native_media_transition_streams_once_then_presents_each_sample() {
    let (live, raster) = replay();
    let media = blueglass_native::platform::Media::from_native(live, native_services::TestServices);
    media.transition_begin().unwrap();
    media.clear((160, 20, 30));
    media.transition_new();
    media.clear((20, 60, 200));
    media.transition_frame(0.5);
    media.present();
    media.check_error().unwrap();
    assert!(raster.compare(&[90, 40, 115, 255].repeat(960 * 544)).0 <= 1);
    media.transition_frame(1.0);
    media.rect(0, 0, 480, 544, (255, 255, 255, 255));
    media.present();
    media.check_error().unwrap();
    let mut expected = Vec::new();
    for _ in 0..544 {
        expected.extend_from_slice(&[255, 255, 255, 255].repeat(480));
        expected.extend_from_slice(&[20, 60, 200, 255].repeat(480));
    }
    assert_eq!(raster.compare(&expected).0, 0);
    media.transition_end();
    media.check_error().unwrap();
    media.clear((1, 2, 3));
    media.present();
    media.check_error().unwrap();
    assert_eq!(raster.compare(&[1, 2, 3, 255].repeat(960 * 544)).0, 0);
}
#[test]
fn native_media_bad_geometry_fails_before_present_and_does_not_publish_screenshot() {
    let (live, _) = replay();
    let media = blueglass_native::platform::Media::from_native(live, native_services::TestServices);
    media.clear((1, 2, 3));
    media.present();
    media.check_error().unwrap();
    media.rect(0, 0, 100, 100, (300, 0, 0, 255));
    media.present();
    assert!(media.check_error().is_err());
    let saves = support::fresh_saves("native-failed-frame");
    let shot = saves.join("slot-001.png");
    assert!(media.screenshot(shot.to_str().unwrap()).is_err());
    assert!(!shot.exists());
}

#[test]
fn actual_native_media_surfaces_system_failure_and_refuses_further_present() {
    use blueglass_native::platform::runtime::{ClockReport, NativeServices, RawSample, SystemIo};
    struct FailedController;
    impl SystemIo for FailedController {
        fn open(&mut self) -> Result<(), String> {
            Ok(())
        }
        fn close(&mut self) {}
        fn sample(&mut self) -> Result<Option<RawSample>, String> {
            Err("Native controller disconnected".into())
        }
        fn ticks(&self) -> u32 {
            123
        }
        fn delay_ms(&mut self, _: u32) -> Result<(), String> {
            Ok(())
        }
        fn clocks(&mut self) -> ClockReport {
            ClockReport {
                rc: [0; 4],
                actual: [444, 222, 222, 111],
            }
        }
    }
    let (live, raster) = replay();
    let services = NativeServices::open(FailedController, native_services::TestServices).unwrap();
    let media = blueglass_native::platform::Media::from_native(live, services);
    media.clear((23, 45, 67));
    media.present();
    media.check_error().unwrap();
    assert_eq!(media.poll(), (0, 0, 0));
    assert!(media
        .check_error()
        .unwrap_err()
        .contains("Native controller disconnected"));
    media.clear((255, 0, 0));
    media.present();
    assert_eq!(raster.compare(&[23, 45, 67, 255].repeat(960 * 544)).0, 0);
}

#[test]
fn native_missing_optional_cursor_returns_false_so_actual_app_keeps_its_assetless_fallback() {
    let (live, _) = replay();
    let media = blueglass_native::platform::Media::from_native(live, native_services::TestServices);
    assert!(!media.wait_cursor(
        blueglass_native::ui::Rect {
            x: 10,
            y: 10,
            w: 18,
            h: 20
        },
        56,
        false
    ));
    media.check_error().unwrap();
    media.clear((1, 2, 3));
    media.present();
    media.check_error().unwrap();
}

#[test]
#[ignore = "read-only real prologue text with explicit CPU/platform mocks and isolated saves"]
fn actual_native_prologue_all_text_paragraphs_and_newlines_render_without_fatal_plain_run() {
    use blueglass_native::{app::App, ir::Op, platform::Media, ui::Page};
    let root = std::path::PathBuf::from(std::env::var_os("BG_NATIVE_ASSET_ROOT").unwrap());
    let saves = support::fresh_saves("native-prologue-real");
    std::fs::create_dir_all(&saves).unwrap();
    let raster = native_raster::Raster::default();
    let mut app = App::open_with_media(root, saves.clone(), false, |data| {
        let painter = Painter::new(
            Fonts::new(data.clone()),
            TextCache::new(raster.clone(), 512, 4)?,
            ImageCache::new(data.clone(), raster.clone(), 12 * 1024 * 1024)?,
        );
        Ok(Media::from_native(
            LiveReplay::new(painter, raster),
            native_services::TestServices,
        ))
    })
    .unwrap();
    app.preferences.motion = false;
    app.preferences.reading_contrast = true;
    app.ui.reset(Page::Reading);
    app.vm.state.stage = blueglass_native::vm::Stage {
        kind: "solid".into(),
        name: "#183048".into(),
        ..Default::default()
    };
    let texts: Vec<_> = app
        .program
        .ops
        .iter()
        .filter_map(|i| match &i.op {
            Op::Text { text, .. } if i.file == "story/story_prologue.rpy" => {
                Some((i.line, text.clone()))
            }
            _ => None,
        })
        .collect();
    let mut checked = 0;
    for (line, text) in texts.iter() {
        app.vm.state.page.push(text.clone());
        if app.vm.state.page.len() > 6 {
            app.vm.state.page.remove(0);
        }
        app.render_at(100000 + checked * 1000).unwrap_or_else(|e| {
            panic!(
                "prologue line={line} bytes={} controls={:?}: {e}",
                text.len(),
                text.chars().filter(|c| c.is_control()).collect::<Vec<_>>()
            )
        });
        app.media.present();
        app.media.check_error().unwrap();
        checked += 1;
    }
    assert!(checked >= 30);
    println!("REAL PROLOGUE {checked} paragraphs including multiline rendered, CPU test not device proof");
    drop(app);
    std::fs::remove_dir_all(saves).unwrap();
}

#[test]
#[ignore = "read-only full native App prologue progression; independent saves, no device execution"]
fn actual_native_start_and_first_ninety_inputs_with_motion_and_advancing_clock() {
    use blueglass_native::platform::runtime::{ClockReport, NativeServices, RawSample, SystemIo};
    use blueglass_native::{app::App, platform::Media, ui::Input};
    #[derive(Clone)]
    struct TestClock(std::rc::Rc<std::cell::Cell<u32>>);
    impl SystemIo for TestClock {
        fn open(&mut self) -> Result<(), String> {
            Ok(())
        }
        fn close(&mut self) {}
        fn sample(&mut self) -> Result<Option<RawSample>, String> {
            Ok(None)
        }
        fn ticks(&self) -> u32 {
            self.0.get()
        }
        fn delay_ms(&mut self, ms: u32) -> Result<(), String> {
            self.0.set(self.0.get() + ms);
            Ok(())
        }
        fn clocks(&mut self) -> ClockReport {
            ClockReport {
                rc: [0; 4],
                actual: [444, 222, 222, 111],
            }
        }
    }
    let clock = TestClock(std::rc::Rc::new(std::cell::Cell::new(1000)));
    let root = std::path::PathBuf::from(std::env::var_os("BG_NATIVE_ASSET_ROOT").unwrap());
    let saves = support::fresh_saves("native-prologue-progression");
    std::fs::create_dir_all(&saves).unwrap();
    let raster = native_raster::Raster::default();
    let mut app = App::open_with_media(root, saves.clone(), false, |data| {
        let painter = Painter::new(
            Fonts::new(data.clone()),
            TextCache::new(raster.clone(), 512, 4)?,
            ImageCache::new(data.clone(), raster.clone(), 12 * 1024 * 1024)?,
        );
        Ok(Media::from_native(
            LiveReplay::new(painter, raster),
            NativeServices::open(clock.clone(), native_services::TestServices)?,
        ))
    })
    .unwrap();
    app.preferences.motion = true;
    app.ui.focus = 1;
    for i in 0..90 {
        clock.0.set(clock.0.get() + 500);
        if app.ui.page == blueglass_native::ui::Page::Confirm {
            app.ui.focus = 0;
        }
        app.input(Input::Confirm)
            .unwrap_or_else(|e| panic!("confirm={i} pc={}: {e}", app.vm.state.pc));
        app.update().unwrap();
        app.render_at(clock.0.get()).unwrap_or_else(|e| {
            panic!(
                "render confirm={i} pc={} page={:?}: {e}",
                app.vm.state.pc, app.ui.page
            )
        });
        app.media.present();
        app.media.check_error().unwrap_or_else(|e| {
            panic!(
                "frame={i} pc={} page={:?}: {e}",
                app.vm.state.pc, app.ui.page
            )
        });
    }
    assert_ne!(app.vm.state.pc, app.program.labels["start"]);
    println!(
        "REAL START 90 confirmations reached pc={} without native fatal",
        app.vm.state.pc
    );
    drop(app);
    std::fs::remove_dir_all(saves).unwrap();
}

#[test]
fn native_measurements_do_not_allocate_or_pin_draw_atlas_glyphs() {
    let root = support::fresh_saves("native-measure-separate");
    std::fs::create_dir_all(root.join("fonts")).unwrap();
    std::fs::write(
        root.join("fonts/jinling-bold.ttf"),
        include_bytes!("fixtures/native-geometry.ttf"),
    )
    .unwrap();
    let data = Data::open(&root).unwrap();
    let raster = native_raster::Raster::default();
    let painter = Painter::new(
        Fonts::new(data.clone()),
        TextCache::new(raster.clone(), 128, 2).unwrap(),
        ImageCache::new(data, raster.clone(), 2 * 1024 * 1024).unwrap(),
    );
    let mut live = LiveReplay::new(painter, raster);
    for size in [18, 24, 32, 48] {
        assert!(live.measure("AV月V", size, 0, false, false).unwrap() > 0);
        assert!(live.measure("A", size, 4, true, false).unwrap() > 0);
    }
    assert_eq!(
        live.stats().1,
        0,
        "CPU measurements must not occupy/recycle render atlas or reserve big frame command arenas"
    );
    let error = live
        .measure("private prose\nnot logged", 24, 0, false, false)
        .unwrap_err();
    assert!(error.contains("first_control=Some(10)"), "{error}");
    assert!(error.contains("draw=false"), "{error}");
    assert!(!error.contains("private prose"), "do not log story content");
    drop(live);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "requires read-only player PAK; isolated saves and mock Vita buttons"]
fn actual_native_history_accepts_multiline_snapshots_through_both_vita_entries() {
    use blueglass_native::{
        app::App,
        platform::{
            runtime::{NativeServices, RawSample},
            Media,
        },
        ui::{Input, Page},
    };
    let root = std::path::PathBuf::from(std::env::var_os("BG_NATIVE_ASSET_ROOT").unwrap());
    let saves = support::fresh_saves("native-history-multiline");
    let raster = native_raster::Raster::default();
    let view = raster.clone();
    let io = native_system::TestSystem::default();
    let mut app = App::open_with_media(root, saves.clone(), false, |data| {
        let painter = Painter::new(
            Fonts::new(data.clone()),
            TextCache::new(raster.clone(), 512, 4)?,
            ImageCache::new(data.clone(), raster.clone(), 12 * 1024 * 1024)?,
        );
        Ok(Media::from_native(
            LiveReplay::new(painter, raster),
            NativeServices::open(io.clone(), native_services::TestServices)?,
        ))
    })
    .unwrap();
    app.preferences.circle_confirm = false;
    app.preferences.motion = true;
    app.vm.state.stage = blueglass_native::vm::Stage {
        kind: "solid".into(),
        name: "#183048".into(),
        ..Default::default()
    };
    let mut snapshot = app.vm.state.clone();
    let first = "這一條早於七行上限。";
    for i in 0..5 {
        snapshot.page.push(format!("{first} {i}"));
        app.vm.history.push_back(snapshot.clone());
    }
    let original =
        "{color=#EEEEEE}一行。\n二行。\n三行。\n四行。\n五行。\n六行。\n七行。\n八行。{/color}";
    snapshot.page.push(original.into());
    app.vm.history.push_back(snapshot.clone());
    app.vm.state = snapshot;
    app.ui.reset(Page::Reading);
    let press = |app: &mut App, buttons| {
        io.push(RawSample {
            buttons,
            now_ms: 1000,
            ..RawSample::default()
        });
        app.poll().unwrap();
        io.push(RawSample {
            now_ms: 1001,
            ..RawSample::default()
        });
        app.poll().unwrap();
    };
    let draw = |app: &App, now| {
        app.render_at(now).expect("multiline history must render");
        app.media.present();
        app.media.check_error().unwrap();
        assert!(!app.quit);
    };
    // A held direction must block a fresh Cross edge even between repeats.
    app.ui.reset(Page::Save);
    for (buttons, now_ms) in [(0x40, 800), (0x4040, 810)] {
        io.push(RawSample {
            buttons,
            now_ms,
            ..Default::default()
        });
        app.poll().unwrap();
    }
    assert!(
        !saves.join("slot-003.json").exists(),
        "held Down must block saving"
    );
    io.push(RawSample {
        buttons: 0x4000,
        now_ms: 820,
        ..Default::default()
    });
    app.poll().unwrap();
    assert!(
        !saves.join("slot-003.json").exists(),
        "release must not replay Confirm"
    );
    io.push(RawSample::default());
    app.poll().unwrap();
    press(&mut app, 0x4000);
    assert!(
        !saves.join("slot-003.json").exists(),
        "confirm must not pass during the settle interval"
    );
    // Advancing the clock causes neither a replay nor a save until a new edge.
    io.set_ticks(1150);
    app.poll().unwrap();
    assert!(!saves.join("slot-003.json").exists());
    let presented = view.presents();
    app.render().unwrap();
    assert_eq!(
        view.presents(),
        presented + 1,
        "first heavy page must submit a status frame"
    );
    app.media.present();
    app.render().unwrap();
    assert_eq!(
        view.presents(),
        presented + 2,
        "warm page must not insert a status frame"
    );
    app.media.present();
    let presented = view.presents();
    press(&mut app, 0x4000);
    assert_eq!(
        view.presents(),
        presented + 1,
        "save must submit one status frame"
    );
    assert!(saves.join("slot-003.json").exists());
    app.ui.reset(Page::Load);
    // Stick directions count, and a slot confirmation is not accepted while held.
    for (buttons, now_ms) in [(0, 1150), (0x4000, 1160)] {
        io.push(RawSample {
            buttons,
            ly: 240,
            now_ms,
            ..Default::default()
        });
        app.poll().unwrap();
    }
    assert_eq!(app.ui.page, Page::Load);
    io.push(RawSample::default());
    app.poll().unwrap();
    io.set_ticks(1300);
    press(&mut app, 0x4000);
    assert_eq!(app.ui.page, Page::Confirm);
    let presented = view.presents();
    app.input(Input::Confirm).unwrap();
    assert_eq!(
        view.presents(),
        presented + 1,
        "load must submit one status frame"
    );
    assert_eq!(app.ui.page, Page::Reading);
    draw(&app, 1000);
    press(&mut app, 0x1000); // Triangle
    assert_eq!(app.ui.page, Page::History);
    draw(&app, 1100);
    for expected in [1, 2, 3, 4, 5, 6, 0] {
        app.input(Input::Down).unwrap();
        assert_eq!(
            app.ui.focus, expected,
            "the multiline history must expose exactly seven rows"
        );
    }
    assert_eq!(
        app.vm.history.back().unwrap().page.last().unwrap(),
        original
    );
    let before = (app.vm.state.pc, app.vm.history.len());
    press(&mut app, 0x0010); // Up from the first history row
    assert_eq!(app.ui.focus_zone, blueglass_native::ui::FocusZone::Back);
    draw(&app, 1400);
    if let Some(dir) = std::env::var_os("BG_SKY_PREVIEWS") {
        let file = std::path::PathBuf::from(dir).join("back-history-populated.png");
        app.media.screenshot(file.to_str().unwrap()).unwrap();
    }
    press(&mut app, 0x4000); // Confirm on Back must not restore a history row
    assert_eq!(app.ui.page, Page::Reading);
    assert_eq!((app.vm.state.pc, app.vm.history.len()), before);
    press(&mut app, 0x0008); // Start
    assert_eq!(app.ui.page, Page::Pause);
    draw(&app, 1500);
    for _ in 0..3 {
        press(&mut app, 0x0040); // Down to History
    }
    press(&mut app, 0x4000); // Cross / Confirm
    assert_eq!(app.ui.page, Page::History);
    draw(&app, 1600);
    press(&mut app, 0x4000); // Restore selected snapshot
    assert_eq!(app.ui.page, Page::Reading);
    assert_eq!(app.vm.state.page.last().unwrap(), original);
    draw(&app, 1700);
    drop(app);
    std::fs::remove_dir_all(saves).unwrap();
}

fn open_language_app(
    root: &std::path::Path,
    saves: &std::path::Path,
) -> blueglass_native::app::App {
    use blueglass_native::{app::App, platform::Media};
    let raster = native_raster::Raster::default();
    App::open_with_media(root.to_owned(), saves.to_owned(), false, |data| {
        // Mirror the native replay cache sizes for real full-screen artwork.
        let painter = Painter::new(
            Fonts::new(data.clone()),
            TextCache::new(raster.clone(), 512, 4)?,
            ImageCache::new(data.clone(), raster.clone(), 12 * 1024 * 1024)?
                .with_auxiliary_roots(None, Some(saves))?,
        );
        Ok(Media::from_native(
            LiveReplay::new(painter, raster),
            native_services::TestServices,
        ))
    })
    .unwrap()
}

#[test]
fn native_app_switches_complete_story_catalogues_and_isolates_saved_snapshots() {
    use blueglass_native::{
        app::App,
        ir::*,
        localized_story::Language,
        ui::{Input, Page},
    };
    use serde_json::json;
    let root = support::fresh_saves("language-fixture-data");
    let saves = support::fresh_saves("language-fixture-saves");
    std::fs::create_dir_all(root.join("locale")).unwrap();
    std::fs::create_dir_all(root.join("fonts")).unwrap();
    std::fs::write(
        root.join("fonts/jinling-bold.ttf"),
        include_bytes!("fixtures/native-geometry.ttf"),
    )
    .unwrap();
    let program = Program {
        version: 1,
        source_id: "language-app-fixture".into(),
        defaults: Default::default(),
        labels: [("start".into(), 0)].into(),
        metadata: json!({"GALLERY_DATA":{"arc":[],"ciel":[],"akiha":[],"hisui":[],"kohaku":[],"others":[]},
            "FLOWCHART_NODES":[{"id":"fixture","cat":"common","day":"day","title":"title","sub":"", "seen_label":"start",
                "branch_label":"start","mode":"continue","thumb":"images/bg.png","cast":"","desc":"","branch_info":"","preset":{}}],
            "FC_MASTER_EDGES":[],"FC_EN_DETAILS":{}}),
        ops: [
            Op::Label {
                name: "start".into(),
            },
            Op::Text {
                text: "中文正文".into(),
            },
            Op::Choice {
                items: vec![Choice {
                    caption: "中文選項".into(),
                    target: 3,
                    condition: None,
                }],
            },
            Op::Wait { seconds: None },
            Op::End,
        ]
        .into_iter()
        .enumerate()
        .map(|(line, op)| Instruction {
            file: "fixture".into(),
            line,
            op,
        })
        .collect(),
    };
    std::fs::write(
        root.join("story.json"),
        serde_json::to_vec(&program).unwrap(),
    )
    .unwrap();
    let payload = |language: &str, story: &str, option: &str| {
        json!({"version":1,"source_id":program.source_id,"language":language,
        "dialogue":[{"pc":1,"text":story}], "choices":[{"pc":2,"item":0,"target":3,"text":option}], "ui":{}})
    };
    let mut en = payload("en", "English text", "English option");
    en["ui"] = serde_json::from_str(include_str!("../../vita_asset_pipeline/ui/en.json")).unwrap();
    std::fs::write(
        root.join("locale/en.json"),
        serde_json::to_vec(&en).unwrap(),
    )
    .unwrap();
    let mut ja = payload("ja", "日本語本文", "日本語選択肢");
    ja["ui"] = serde_json::from_str(include_str!("../../vita_asset_pipeline/ui/ja.json")).unwrap();
    std::fs::write(
        root.join("locale/ja.json"),
        serde_json::to_vec(&ja).unwrap(),
    )
    .unwrap();
    let open = || open_language_app(&root, &saves);
    let change = |app: &mut App, input: Input| {
        app.ui.reset(Page::Title);
        app.ui.open(Page::Settings);
        app.ui.tab = 3;
        app.ui.focus = 1;
        app.input(input).unwrap();
    };
    // UI-only installations must obey the same title-only rule as full packs.
    let bare = support::fresh_saves("language-ui-only");
    std::fs::copy(root.join("story.json"), bare.join("story.json")).unwrap();
    let mut no_pack = open_language_app(&bare, &saves);
    no_pack.ui.reset(Page::Reading);
    no_pack.input(Input::Start).unwrap();
    no_pack.ui.open(Page::Settings);
    no_pack.ui.tab = 3;
    no_pack.input(Input::Down).unwrap();
    assert_eq!(no_pack.ui.focus, 2, "skip the unavailable language row");
    no_pack.input(Input::Up).unwrap();
    assert_eq!(no_pack.ui.focus, 0);
    no_pack.ui.focus = 1;
    no_pack.input(Input::Right).unwrap();
    assert!(!no_pack.preferences.english);
    assert_eq!(no_pack.status, "請返回標題後切換語言");
    drop(no_pack);
    std::fs::remove_dir_all(bare).unwrap();
    let mut app = open();
    app.preferences.motion = false;
    app.ui.reset(Page::Reading);
    app.advance().unwrap();
    app.input(Input::QuickSave).unwrap();
    let chinese_before = std::fs::read(saves.join("quick.json")).unwrap();
    change(&mut app, Input::Right);
    assert_eq!(app.story_language(), Language::English);
    assert_eq!(app.program.source_id, program.source_id);
    assert_eq!(
        app.program.ops[1].op,
        Op::Text {
            text: "English text".into()
        }
    );
    assert!(app.vm.history.is_empty());
    app.ui.reset(Page::Reading);
    app.advance().unwrap();
    assert_eq!(app.vm.state.page, ["English text"]);
    app.advance().unwrap();
    assert_eq!(app.choices, ["English option"]);
    app.input(Input::QuickSave).unwrap();
    assert_eq!(
        std::fs::read(saves.join("quick.json")).unwrap(),
        chinese_before
    );
    let en_save = std::fs::read_dir(&saves)
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|p| {
            p.file_name().unwrap().to_string_lossy().starts_with("en-")
                && p.extension().unwrap() == "json"
        })
        .unwrap();
    let english_before = std::fs::read(en_save).unwrap();
    // Cannot change a live reading session via the pause settings screen.
    app.input(Input::Start).unwrap();
    app.ui.open(Page::Settings);
    app.ui.tab = 3;
    app.ui.focus = 1;
    app.input(Input::Right).unwrap();
    assert_eq!(app.story_language(), Language::English);
    drop(app);
    let mut app = open();
    assert_eq!(app.story_language(), Language::English);
    app.preferences.motion = false;
    app.input(Input::QuickLoad).unwrap();
    assert_eq!(app.message, "Load quick save?");
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.choices, ["English option"]);
    change(&mut app, Input::Right);
    assert_eq!(app.story_language(), Language::Japanese);
    assert_eq!(
        app.program.ops[1].op,
        Op::Text {
            text: "日本語本文".into()
        }
    );
    // Confirmations are opened then cancelled, never executed on the test slots.
    app.ui.reset(Page::Reading);
    app.advance().unwrap();
    app.input(Input::QuickSave).unwrap();
    app.ui.open(Page::Save);
    app.ui.focus = 1;
    app.input(Input::Confirm).unwrap(); // create slot 2 in the Japanese namespace
    for (page, focus, input, expected) in [
        (Page::Save, 1, Input::History, "セーブ 2 を削除しますか？"),
        (Page::Load, 1, Input::Confirm, "セーブ 2 を読み込みますか？"),
        (Page::Save, 1, Input::Confirm, "セーブ 2 を上書きしますか？"),
        (
            Page::Save,
            blueglass_native::ui::QUICK_SLOT_FOCUS,
            Input::Confirm,
            "クイックセーブを上書きしますか？",
        ),
        (
            Page::Load,
            blueglass_native::ui::QUICK_SLOT_FOCUS,
            Input::Confirm,
            "クイックセーブを読み込みますか？",
        ),
        (
            Page::Reading,
            0,
            Input::QuickLoad,
            "クイックセーブを読み込みますか？",
        ),
    ] {
        app.ui.reset(page);
        app.ui.focus = focus;
        app.input(input).unwrap();
        assert_eq!(app.ui.page, Page::Confirm);
        assert_eq!(app.message, expected);
        app.input(Input::Back).unwrap();
        assert_eq!(app.ui.page, page);
    }
    // The startup warning must be readable even when its selected pack is unusable.
    let preferences_before = std::fs::read(saves.join("preferences.json")).unwrap();
    let mut incomplete = ja.clone();
    incomplete["ui"].as_object_mut().unwrap().remove("選項設置");
    std::fs::write(
        root.join("locale/ja.json"),
        serde_json::to_vec(&incomplete).unwrap(),
    )
    .unwrap();
    let fallback = open();
    assert_eq!(fallback.story_language(), Language::Chinese);
    assert!(fallback.status.contains("中国語"), "{}", fallback.status);
    assert_eq!(
        std::fs::read(saves.join("preferences.json")).unwrap(),
        preferences_before
    );
    assert_eq!(
        std::fs::read(saves.join("quick.json")).unwrap(),
        chinese_before
    );
    drop(fallback);
    std::fs::write(
        root.join("locale/ja.json"),
        serde_json::to_vec(&ja).unwrap(),
    )
    .unwrap();
    change(&mut app, Input::Right);
    assert_eq!(app.story_language(), Language::Chinese);
    assert_eq!(
        serde_json::to_value(&app.program).unwrap(),
        serde_json::to_value(&program).unwrap()
    );
    app.input(Input::QuickLoad).unwrap();
    assert_eq!(app.message, "讀取快捷存檔？");
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.vm.state.page, ["中文正文"]);
    assert_eq!(
        std::fs::read(saves.join("quick.json")).unwrap(),
        chinese_before
    );
    assert_eq!(
        std::fs::read_dir(&saves)
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.path())
            .find(
                |p| p.file_name().unwrap().to_string_lossy().starts_with("en-")
                    && p.extension().unwrap() == "json"
            )
            .map(std::fs::read)
            .unwrap()
            .unwrap(),
        english_before
    );
    drop(app);
    std::fs::remove_dir_all(root).unwrap();
    std::fs::remove_dir_all(saves).unwrap();
}

/// Private player data is read exclusively from the pack. Saves never use its directory.
#[test]
#[ignore = "requires BG_REVIEWED_LANGUAGE_PAK, a directory containing a full trilingual PAK"]
fn supplied_pack_switches_story_and_restores_each_language_after_restart() {
    use blueglass_native::{
        app::App,
        localized_story::Language,
        ui::{Input::*, Page},
    };
    use sha2::{Digest, Sha256};
    let root = std::path::PathBuf::from(std::env::var_os("BG_REVIEWED_LANGUAGE_PAK").unwrap());
    assert!(Data::open(&root).unwrap().packed());
    let saves = support::fresh_saves("trilingual-pak");
    let open = || {
        let mut app = open_language_app(&root, &saves);
        app.preferences.motion = false;
        app
    };
    let draw = |app: &App| {
        app.render_at(1000).unwrap();
        app.media.present();
        app.media.check_error().unwrap();
    };
    let cases = [
        (
            Language::Chinese,
            "開始新的物語？",
            "25e38646f4af69176c88f05de4ec7c1b71d78e46008d77152f1d5e774f89fbd8",
        ),
        (
            Language::English,
            "Start a new story?",
            "bb7dc521c8400db8ca8d90dc4019764df491a2b1e6614f05c94d8ab3fe948871",
        ),
        (
            Language::Japanese,
            "新しく物語を始めますか？",
            "81947fbf3a6df8e951b747361fb86f8b9b254c8a1ba21fe4c84b7db57a44cd72",
        ),
    ];
    let check_opening = |app: &App, digest: &str| {
        assert_eq!(app.ui.page, Page::Reading);
        assert_eq!(app.vm.state.page.len(), 1);
        assert_eq!(
            format!("{:x}", Sha256::digest(&app.vm.state.page[0])),
            digest
        );
        draw(app);
    };
    let mut app = open();
    let snapshot = |app: &App, name: &str| {
        if let Some(dir) = std::env::var_os("BG_SKY_PREVIEWS") {
            let file = std::path::PathBuf::from(dir).join(format!("{name}.png"));
            app.media.screenshot(file.to_str().unwrap()).unwrap();
        }
    };
    if std::env::var_os("BG_SKY_PREVIEWS").is_some() {
        for page in [
            Page::Load,
            Page::Gallery,
            Page::Music,
            Page::Chart,
            Page::Settings,
        ] {
            app.ui.reset(page);
            draw(&app);
            snapshot(&app, &format!("{page:?}"));
        }
        app.ui.reset(Page::Title);
    }
    for (i, &(language, prompt, digest)) in cases.iter().enumerate() {
        assert_eq!(app.story_language(), language);
        assert_eq!(app.ui.page, Page::Title);
        app.input(Right).unwrap();
        app.input(Confirm).unwrap();
        assert_eq!(app.message, prompt);
        app.input(Confirm).unwrap();
        check_opening(&app, digest);
        app.input(QuickSave).unwrap();
        drop(app);
        app = open();
        assert_eq!(app.story_language(), language);
        app.input(QuickLoad).unwrap();
        assert_eq!(app.ui.page, Page::Confirm);
        app.input(Confirm).unwrap();
        check_opening(&app, digest);
        app.input(Start).unwrap();
        for _ in 0..6 {
            app.input(Down).unwrap();
        }
        for key in [Confirm, R, R, R, Down] {
            app.input(key).unwrap();
        }
        assert_eq!(
            (app.ui.page, app.ui.tab, app.ui.focus),
            (Page::Settings, 3, 2)
        );
        draw(&app);
        snapshot(&app, &format!("locked-{}", language.code()));
        app.input(Up).unwrap();
        assert_eq!(app.ui.focus, 0);
        app.input(R).unwrap();
        app.input(Down).unwrap();
        draw(&app);
        let original_font = app.preferences.font;
        app.input(Right).unwrap();
        assert_ne!(app.preferences.font, original_font);
        snapshot(&app, &format!("font-busy-{}", language.code()));
        draw(&app);
        app.input(Left).unwrap();
        assert_eq!(app.preferences.font, original_font);
        draw(&app);
        app.input(Back).unwrap();
        app.input(Back).unwrap();
        assert_eq!(app.ui.page, Page::Reading);
        assert_eq!(app.story_language(), language);
        // Pause -> Return to title -> Settings -> Controls -> Story language.
        app.input(Start).unwrap();
        for _ in 0..7 {
            app.input(Down).unwrap();
        }
        for key in [Confirm, Confirm, Down, Right, Right, Confirm, R, R, R, Down] {
            app.input(key).unwrap();
        }
        assert_eq!(
            (app.ui.page, app.ui.tab, app.ui.focus),
            (Page::Settings, 3, 1)
        );
        draw(&app);
        snapshot(&app, &format!("enabled-{}", language.code()));
        app.input(Right).unwrap();
        snapshot(&app, &format!("busy-{}", language.code()));
        assert_eq!(app.story_language(), cases[(i + 1) % cases.len()].0);
        assert!(app.vm.history.is_empty());
        draw(&app);
        app.input(Back).unwrap();
        // Returning to title restores focus on Settings. Go back to Continue.
        for key in [Up, Left, Left] {
            app.input(key).unwrap();
        }
        assert_eq!(app.ui.focus, 0);
        app.input(QuickLoad).unwrap();
        if i < 2 {
            assert_eq!(
                app.ui.page,
                Page::Title,
                "other languages must not expose a save"
            );
        } else {
            assert_eq!(app.ui.page, Page::Confirm);
            app.input(Confirm).unwrap();
            check_opening(&app, cases[0].2);
        }
    }
    drop(app);
    std::fs::remove_dir_all(saves).unwrap();
}

#[test]
#[ignore = "requires BG_REVIEWED_LANGUAGE_PAK; isolated native navigation and rendering"]
fn supplied_pack_header_back_is_reachable_and_preserves_content() {
    use blueglass_native::ui::{FocusZone, Input, Page};
    let root = std::path::PathBuf::from(std::env::var_os("BG_REVIEWED_LANGUAGE_PAK").unwrap());
    let saves = support::fresh_saves("header-navigation");
    let mut app = open_language_app(&root, &saves);
    app.preferences.motion = false;
    let pc = app.vm.state.pc;
    for (page, focus, tabs) in [
        (Page::Settings, 0, true),
        (Page::Load, 1, false),
        (Page::Save, 0, false),
        (Page::Gallery, 8, true),
        (Page::Chart, 0, true),
        (Page::Affection, 0, true),
        (Page::Pause, 0, false),
        (Page::History, 0, false),
        (Page::Extras, 0, false),
        (Page::Music, 0, false),
        (Page::Music, 14, false),
        (Page::Help, 0, false),
        (Page::About, 0, false),
        (Page::Data, 0, false),
        (Page::ChartDetail, 0, true),
    ] {
        app.ui.reset(Page::Reading);
        if page == Page::ChartDetail {
            app.ui.open(Page::Chart);
            app.input(Input::Confirm).unwrap();
        } else {
            app.ui.open(page);
        }
        app.ui.focus = focus;
        if tabs {
            app.input(Input::Up).unwrap();
            assert_eq!(app.ui.focus_zone, FocusZone::Tabs, "{page:?}");
        }
        app.input(Input::Up).unwrap();
        assert_eq!(app.ui.focus_zone, FocusZone::Back, "{page:?}");
        let before = (app.ui.tab, app.ui.slot_page, app.preferences.aspect);
        for key in [Input::Up, Input::Left, Input::History, Input::QuickLoad] {
            app.input(key).unwrap();
            assert_eq!((app.ui.page, app.ui.focus_zone), (page, FocusZone::Back));
        }
        assert_eq!(
            before,
            (app.ui.tab, app.ui.slot_page, app.preferences.aspect)
        );
        app.render_at(1000).unwrap();
        app.media.present();
        app.media.check_error().unwrap();
        if let Some(dir) = std::env::var_os("BG_SKY_PREVIEWS") {
            let file = std::path::PathBuf::from(dir).join(format!("back-{page:?}-{focus}.png"));
            app.media.screenshot(file.to_str().unwrap()).unwrap();
        }
        app.input(Input::Down).unwrap();
        if tabs {
            assert_eq!(app.ui.focus_zone, FocusZone::Tabs);
            app.input(Input::Down).unwrap();
        }
        assert_eq!(
            (app.ui.focus_zone, app.ui.focus),
            (FocusZone::Content, focus),
            "{page:?}"
        );
        app.input(Input::Up).unwrap();
        if tabs {
            app.input(Input::Up).unwrap();
        }
        app.input(Input::Confirm).unwrap();
        assert_eq!(
            app.ui.page,
            if page == Page::ChartDetail {
                Page::Chart
            } else {
                Page::Reading
            },
            "{page:?}"
        );
        assert_eq!(app.vm.state.pc, pc);
    }
    for page in [
        Page::Settings,
        Page::Gallery,
        Page::Chart,
        Page::Affection,
        Page::ChartDetail,
    ] {
        app.ui.reset(page);
        for key in [Input::Up, Input::Right] {
            app.input(key).unwrap();
        }
        assert_eq!(
            (app.ui.tab, app.ui.focus_zone),
            (1, FocusZone::Tabs),
            "{page:?}"
        );
        app.input(Input::Confirm).unwrap();
        assert_eq!((app.ui.page, app.ui.focus_zone), (page, FocusZone::Content));
    }
    app.ui.reset(Page::Title);
    app.ui.open(Page::Settings);
    app.ui.tab = blueglass_native::ui::SETTINGS_ABOUT_TAB;
    for key in [Input::Up, Input::Up, Input::Down, Input::Confirm] {
        app.input(key).unwrap();
    }
    assert_eq!(app.ui.focus_zone, FocusZone::Tabs);
    app.input(Input::Up).unwrap();
    app.input(Input::Back).unwrap();
    assert_eq!(app.ui.page, Page::Title);
    app.ui.open(Page::Chart);
    app.input(Input::Down).unwrap();
    assert_ne!(app.ui.focus, 0);
    app.input(Input::Up).unwrap();
    assert_eq!(app.ui.focus_zone, FocusZone::Content);
    for _ in 0..2 {
        app.input(Input::Up).unwrap();
    }
    assert_eq!(app.ui.focus_zone, FocusZone::Back);
    app.chart_touch(770, 120).unwrap();
    assert_eq!(app.ui.page, Page::ChartDetail);
    app.input(Input::Back).unwrap();
    assert_eq!(
        (app.ui.page, app.ui.focus_zone),
        (Page::Chart, FocusZone::Content)
    );
    assert!(!saves.join("slot-001.json").exists());
    drop(app);
    std::fs::remove_dir_all(saves).unwrap();
}
