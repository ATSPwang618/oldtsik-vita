#![cfg(all(feature = "test-input", feature = "native-assets"))]
#[path = "support/native_raster.rs"]
mod native_raster;
mod support;
use blueglass_native::{
    app::App,
    native_assets::{Fonts, ImageCache, PaintOp, Painter, TextCache, UiReplay},
    pak::Data,
    ui::Page,
};
#[test]
#[ignore = "read-only player data App render integration; independent temporary saves"]
fn existing_app_pages_record_once_and_submit_through_native_painter_services() {
    std::env::set_var("SDL_VIDEODRIVER", "dummy");
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let root = std::env::var_os("BG_NATIVE_ASSET_ROOT")
        .map(std::path::PathBuf::from)
        .expect("BG_NATIVE_ASSET_ROOT");
    let saves = std::env::var_os("BG_NATIVE_APP_SAVES")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| support::fresh_saves("native-app-capture"));
    std::fs::create_dir_all(&saves).unwrap();
    let mut app = App::new(root.clone(), saves.clone()).unwrap();
    // Separate native App comparison uses explicit silent test services. Match
    // that audio STATE only; audio correctness is outside this pixel test.
    if std::env::var_os("BG_NATIVE_APP_REFERENCE").is_some() {
        app.media.music("", 0).unwrap();
        app.media.ambient("").unwrap();
    }
    app.preferences.motion = false;
    let data = Data::open(&root).unwrap();
    let device = native_raster::Raster::default();
    let raster = device.clone();
    let painter = Painter::new(
        Fonts::new(data.clone()),
        TextCache::new(device.clone(), 512, 4).unwrap(),
        ImageCache::new(data, device.clone(), 12 * 1024 * 1024)
            .unwrap()
            .with_auxiliary_roots(None, Some(&saves))
            .unwrap(),
    );
    let mut replay = UiReplay::new(painter, device);
    let mut pixel_failures = Vec::new();
    for (page, index) in [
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
    .zip(0u32..)
    {
        app.ui.reset(page);
        let before_pc = app.vm.state.pc;
        let tape = app.native_paint_at(1000 + index * 1000).unwrap();
        let after_pc = app.vm.state.pc;
        assert!(
            tape.operations()
                .iter()
                .any(|op| matches!(op, PaintOp::UiBegin { .. })),
            "{page:?}"
        );
        let stats = replay
            .render(&tape)
            .unwrap_or_else(|e| panic!("{page:?}: {e}"));
        let shot = saves.join("reference.png");
        app.media.screenshot(shot.to_str().unwrap()).unwrap();
        if let Some(folder) = std::env::var_os("BG_NATIVE_APP_REFERENCE") {
            let folder = std::path::PathBuf::from(folder);
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::copy(&shot, folder.join(format!("{page:?}.png"))).unwrap();
        }
        let png =
            blueglass_native::native_assets::Png::decode(&std::fs::read(&shot).unwrap()).unwrap();
        let difference = raster.compare(&png.rgba);
        println!(
            "APP PIXEL COMPARE {page:?}: max={} pixels_over3={} total_delta={}",
            difference.0, difference.1, difference.2
        );
        if difference.1 > 0 {
            println!(
                "APP PIXEL SAMPLES {page:?}: {:?}",
                raster.differences(&png.rgba)
            );
            pixel_failures.push((page, difference));
        }
        replay.render(&tape).unwrap();
        assert_eq!(app.vm.state.pc, after_pc);
        assert_eq!(before_pc, after_pc, "render must not advance VM");
        println!("APP NATIVE REPLAY {page:?}: {stats:?}");
    }
    // Exercise populated content, not just locked/empty default page shells.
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
    let tape = app.native_paint_at(30000).unwrap();
    assert!(tape
        .operations()
        .iter()
        .any(|op| matches!(op, PaintOp::Story { .. })));
    export_reference(&app.media, "reading-populated");
    replay.render(&tape).unwrap();
    println!(
        "APP NATIVE REPLAY populated Reading: {} ops",
        tape.operations().len()
    );
    app.vm.state.stage.kind = "bg".into();
    app.vm.state.stage.name = "bg_01a".into();
    for aspect in 0..3 {
        app.preferences.aspect = aspect;
        let tape = app.native_paint_at(30500 + aspect as u32).unwrap();
        assert!(tape
            .operations()
            .iter()
            .any(|op| matches!(op, PaintOp::Stage { .. })));
        replay
            .render(&tape)
            .unwrap_or_else(|e| panic!("populated stage aspect{aspect}: {e}"));
        export_reference(&app.media, &format!("reading-aspect-{aspect}"));
        println!(
            "APP NATIVE REPLAY populated background aspect{aspect}: {} ops",
            tape.operations().len()
        );
    }
    app.vm.state.stage.kind = "solid".into();
    app.vm.state.stage.name = "#183048".into();
    for tab in 0..blueglass_native::ui::SETTINGS_TAB_COUNT {
        app.ui.reset(Page::Settings);
        app.ui.tab = tab;
        let tape = app.native_paint_at(31000 + tab as u32 * 1000).unwrap();
        replay
            .render(&tape)
            .unwrap_or_else(|e| panic!("settings tab {tab}: {e}"));
        export_reference(&app.media, &format!("settings-{tab}"));
        println!(
            "APP NATIVE REPLAY Settings tab {tab}: {} ops",
            tape.operations().len()
        );
    }
    app.ui.reset(Page::Save);
    app.ui.focus = 0;
    app.input(blueglass_native::ui::Input::Confirm).unwrap();
    assert!(saves.join("slot-001.png").is_file());
    app.ui.reset(Page::Save);
    let tape = app.native_paint_at(42000).unwrap();
    assert!(tape
        .operations()
        .iter()
        .any(|op| matches!(op,PaintOp::Image{path,..}if path.contains("slot-001.png"))));
    replay.render(&tape).unwrap();
    println!(
        "APP NATIVE REPLAY Save populated isolated thumbnail: {} ops",
        tape.operations().len()
    );
    app.vm.global.vars.insert(
        "persistent.unlock_all_routes".into(),
        blueglass_native::ir::Value::Bool(true),
    );
    app.ui.reset(Page::Gallery);
    app.ui.tab = 1;
    app.ui.focus = 0;
    let tape = app.native_paint_at(45000).unwrap();
    replay.render(&tape).unwrap();
    app.input(blueglass_native::ui::Input::Confirm).unwrap();
    assert_eq!(app.ui.page, Page::Viewer);
    let tape = app.native_paint_at(46000).unwrap();
    replay.render(&tape).unwrap();
    println!("APP NATIVE REPLAY populated Gallery/Viewer: success");
    assert!(
        pixel_failures.is_empty(),
        "Native App pixel parity gaps: {pixel_failures:?}"
    );
    // Motion frames execute the real App style sampler ONCE; replay only draws.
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
        let tape = app.native_paint_at(now).unwrap();
        let pc = app.vm.state.pc;
        replay.render(&tape).unwrap();
        let shot = saves.join("motion-reference.png");
        app.media.screenshot(shot.to_str().unwrap()).unwrap();
        let png =
            blueglass_native::native_assets::Png::decode(&std::fs::read(shot).unwrap()).unwrap();
        export_reference(&app.media, &format!("motion-{page:?}-{now}"));
        let delta = raster.compare(&png.rgba);
        println!("APP MOTION PIXEL {page:?} at {now}: {delta:?}");
        assert_eq!(delta.1, 0, "motion {page:?} at {now}: {delta:?}");
        assert_eq!(app.vm.state.pc, pc);
    }
    drop(replay);
    drop(app);
    std::fs::remove_dir_all(saves).unwrap();
}

fn export_reference(media: &blueglass_native::platform::Media, key: &str) {
    if let Some(folder) = std::env::var_os("BG_NATIVE_APP_REFERENCE") {
        let path = std::path::PathBuf::from(folder).join(format!("{key}.png"));
        media.screenshot(path.to_str().unwrap()).unwrap();
    }
}
