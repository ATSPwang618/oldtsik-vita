#![cfg(all(feature = "media", feature = "test-input"))]
mod support;
use blueglass_native::{app::App, platform::RenderWork, ui::Page};

#[test]
fn stable_ui_work_survey() {
    std::env::set_var("SDL_VIDEODRIVER", "dummy");
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("local-data");
    extern "C" {
        fn bg_test_frame_pace_ms(flags: i32) -> i32;
    }
    unsafe {
        assert_eq!(
            bg_test_frame_pace_ms(4),
            0,
            "VSync must not receive another 10 ms sleep"
        );
        assert_eq!(
            bg_test_frame_pace_ms(0),
            10,
            "non-VSync fallback must not busy-loop"
        );
    }
    RenderWork::enable(true);
    let mut app = App::new(root, support::fresh_saves("render-work")).unwrap();
    app.preferences.motion = false;
    let mut report = serde_json::Map::new();
    for page in [
        Page::Title,
        Page::Settings,
        Page::Chart,
        Page::Gallery,
        Page::Music,
        Page::Pause,
    ] {
        app.ui.reset(page);
        for i in 0..3 {
            app.render_at(1000 + i * 1000).unwrap();
            app.media.present();
        }
        let before = RenderWork::snapshot();
        for i in 0..3 {
            app.render_at(4000 + i * 1000).unwrap();
            app.media.present();
        }
        let work = RenderWork::snapshot().since(before);
        println!("WORK {page:?} {work:?}");
        report.insert(format!("{page:?}"), serde_json::to_value(work).unwrap());
        if let Some(folder) = std::env::var_os("BG_WORK_SHOTS") {
            let folder = std::path::PathBuf::from(folder);
            std::fs::create_dir_all(&folder).unwrap();
            app.media
                .screenshot(folder.join(format!("{page:?}.png")).to_str().unwrap())
                .unwrap();
        }
    }
    if let Some(path) = std::env::var_os("BG_WORK_REPORT") {
        std::fs::write(path, serde_json::to_vec_pretty(&report).unwrap()).unwrap();
    }
    let text = "同字不同色・Font colour";
    app.media.text(text, 100, 100, 24, 0, (255, 255, 255));
    let expected_width = app.media.width(text, 24, 0);
    let before = RenderWork::snapshot();
    for value in 0..128 {
        app.media
            .text(text, 100, 100, 24, 0, (value, 255 - value, 128));
        assert_eq!(app.media.width(text, 24, 0), expected_width);
    }
    let work = RenderWork::snapshot().since(before);
    assert_eq!(
        work.rasterizations, 0,
        "recolouring must reuse glyph textures"
    );
    assert_eq!(work.font_reads, 0, "recolouring must not access fonts");
    assert_eq!(work.measure_calls, 0, "warm width must remain cached");
    RenderWork::enable(false);
    for (page, work) in report {
        assert_eq!(
            work["font_reads"], 0,
            "{page}: warm UI must not re-read font streams"
        );
        assert_eq!(work["measure_calls"], 0, "{page}: widths must be cached");
        assert_eq!(
            work["metric_calls"], 0,
            "{page}: visible-ink centering must be cached"
        );
        assert_eq!(
            work["cmap_checks"], 0,
            "{page}: glyph coverage must be cached"
        );
        assert_eq!(
            work["ui_passes"], 3,
            "{page}: settled UI needs one offscreen pass per frame"
        );
        assert_eq!(
            work["ui_copies"], 3,
            "{page}: settled UI needs only one full-screen copy per frame"
        );
    }
}
