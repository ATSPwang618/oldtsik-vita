#![cfg(feature = "test-input")]
mod support;
use blueglass_native::{
    app::App,
    platform::Media,
    ui::{save_rect, Input, Page},
};
use std::path::PathBuf;
static SDL: std::sync::Mutex<()> = std::sync::Mutex::new(());
#[test]
fn recommended_font_is_real_persistent_and_does_not_reset_other_settings() {
    let _lock = SDL.lock().unwrap();
    std::env::set_var("SDL_VIDEODRIVER", "dummy");
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let base = std::env::var_os("BG_TEST_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    let saves = support::fresh_saves("handheld-polish");
    let mut app = App::new(base.join("local-data"), saves.clone()).unwrap();
    app.preferences.motion = false;
    app.preferences.font = 0;
    app.preferences.volume = [35, 40, 45];
    let vm = app.vm.state.clone();
    app.ui.open(Page::Settings);
    app.ui.tab = 4;
    app.ui.focus = 5;
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.preferences.font, 3);
    assert_eq!(app.preferences.volume, [35, 40, 45]);
    assert_eq!(app.vm.state, vm);
    let info = app.media.font_info(4, "月");
    assert!(info.loaded);
    assert_eq!(info.actual_face, 4);
    assert!(info.path.ends_with("jinling-bold.ttf"));
    assert!(!info.family.is_empty());
    let label = "物語圖譜 025";
    let bold = app.media.font_info(4, label);
    let title = app.media.font_info(7, label);
    assert_eq!(bold.actual_face, 4);
    assert_eq!(title.actual_face, 7);
    assert!(title.path.ends_with("jinwen-title-alt.ttf"));
    let body_width = app.media.width(label, 18, 4);
    // CJK advances alone can coincide. Use the rendered ink to distinguish the faces.
    app.media.clear((0, 0, 0));
    for (i, face) in [0, 1, 4, 7].into_iter().enumerate() {
        app.media
            .text(label, 30 + i as i32 * 200, 40, 18, face, (255, 255, 255));
    }
    let pixels = |x| {
        (39..67)
            .flat_map(|y| (x..x + 130).map(move |x| (x, y)))
            .map(|(x, y)| app.media.test_output_rgb(x, y).unwrap())
            .collect::<Vec<_>>()
    };
    let interior = pixels(430);
    assert_ne!(interior, pixels(630), "Bold and W3-1 have different ink");
    assert!(
        pixels(30) == interior && pixels(230) == interior,
        "both interior styles resolve to Bold"
    );
    assert_eq!(app.media.width(label, 18, 0), body_width, "interior labels");
    assert_eq!(
        app.media.width(label, 18, 1),
        body_width,
        "interior page headings"
    );
    assert_eq!(
        app.media.width("‹物語圖譜 025", 18, 0),
        app.media.width("‹", 18, 4) + body_width,
        "only the unsupported chevron falls back"
    );
    app.ui.open(Page::Save);
    let r = save_rect(1);
    app.media.inject_tap(r.x + 10, r.y + 10);
    for _ in 0..32 {
        app.poll().unwrap();
    }
    assert_eq!(app.ui.focus, 1);
    app.shutdown().unwrap();
    drop(app);
    let mut reopened = App::new(base.join("local-data"), saves).unwrap();
    assert_eq!(reopened.preferences.font, 3);
    reopened.shutdown().unwrap();
    drop(reopened);
    let missing = support::fresh_saves("missing-font");
    std::fs::create_dir_all(missing.join("fonts")).unwrap();
    std::fs::copy(
        base.join("local-data/fonts/body.ttf"),
        missing.join("fonts/body.ttf"),
    )
    .unwrap();
    let media = Media::new(missing.to_str().unwrap()).unwrap();
    let info = media.font_info(4, "月");
    assert!(!info.loaded);
    assert_eq!(info.actual_face, 0);
    drop(media);
}
#[test]
fn compositor_blends_actual_pixels_and_keeps_story_targets_separate() {
    let _lock = SDL.lock().unwrap();
    std::env::set_var("SDL_VIDEODRIVER", "dummy");
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let base = std::env::var_os("BG_TEST_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    let media = Media::new(base.join("local-data").to_str().unwrap()).unwrap();
    media.transition_begin().unwrap();
    media.clear((24, 48, 72));
    media.transition_new();
    media.clear((72, 48, 24));
    media.transition_end();
    assert!(media.ui_begin(false, false));
    media.clear((240, 0, 0));
    media.ui_end(255, 0);
    assert!(media.ui_begin(true, false));
    media.clear((0, 0, 240));
    media.ui_end(128, 0);
    let rgb = media.test_output_rgb(400, 300).unwrap();
    assert!(rgb[0] > 100 && rgb[2] > 100, "{rgb:?}");
    assert_eq!(
        media.test_transition_rgb(false, 400, 300).unwrap(),
        [24, 48, 72]
    );
    assert_eq!(
        media.test_transition_rgb(true, 400, 300).unwrap(),
        [72, 48, 24]
    );
    // An interrupted change starts at the actually displayed blend, not an obsolete page.
    assert!(media.ui_begin(true, false));
    media.clear((0, 240, 0));
    media.ui_end(0, 0);
    let interrupted = media.test_output_rgb(400, 300).unwrap();
    assert_eq!(rgb, interrupted);
    assert!(media.ui_begin(false, false));
    media.clear((0, 240, 0));
    media.ui_end(255, 0);
    assert_eq!(media.test_output_rgb(400, 300).unwrap(), [0, 240, 0]);
}
