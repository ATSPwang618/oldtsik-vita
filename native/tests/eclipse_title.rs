#![cfg(feature = "test-input")]
use blueglass_native::{
    affection::ENDINGS,
    app::App,
    ir::Value,
    ui::{Input, Page},
};
use std::path::PathBuf;

#[test]
fn eclipse_title_uses_global_unlock_without_changing_menu_navigation() {
    std::env::set_var("SDL_VIDEODRIVER", "dummy");
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let root = std::env::var_os("BG_TEST_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
        .join("local-data");
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let saves =
        std::env::temp_dir().join(format!("blueglass-eclipse-{}-{stamp}", std::process::id()));
    let mut app = App::new(root, saves).unwrap();
    app.preferences.motion = false;
    let probe = |app: &App| {
        app.render().unwrap();
        [(390, 100), (535, 148), (420, 185)].map(|(x, y)| app.media.test_output_rgb(x, y).unwrap())
    };
    let normal = probe(&app);
    for (i, ending) in ENDINGS.iter().enumerate() {
        app.vm
            .global
            .vars
            .insert(format!("persistent.{}", ending.flag), Value::Number(1.0));
        if i < 8 {
            assert_eq!(probe(&app), normal);
        }
    }
    assert_eq!(app.vm.cleared_count(), 9);
    let eclipse = probe(&app);
    assert_ne!(
        normal, eclipse,
        "ninth canonical ending must switch the actual title artwork"
    );
    for ending in ENDINGS {
        app.vm
            .global
            .vars
            .remove(&format!("persistent.{}", ending.flag));
    }
    app.vm.global.seen_labels.insert("eclipse".into());
    assert_eq!(probe(&app), eclipse);
    app.vm.global.seen_labels.remove("eclipse");
    app.vm
        .global
        .vars
        .insert("persistent.unlock_all_routes".into(), Value::Bool(true));
    assert_eq!(
        app.vm.cleared_count(),
        0,
        "master unlock must not manufacture clear counts"
    );
    assert_eq!(probe(&app), eclipse);
    app.input(Input::Left).unwrap();
    assert_eq!(app.ui.focus, 3);
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.ui.page, Page::Chart);
    app.input(Input::Back).unwrap();
    app.input(Input::R).unwrap();
    assert_eq!(app.ui.page, Page::Extras);
    app.input(Input::Back).unwrap();
    assert_eq!(app.ui.page, Page::Title);
    assert_eq!(app.ui.focus, 3);
    assert_eq!(probe(&app), eclipse);
    let fixed = |ms| {
        app.test_draw_eclipse_title_at(ms).unwrap();
        [(480, 40), (343, 35), (347, 310)].map(|(x, y)| app.media.test_output_rgb(x, y).unwrap())
    };
    let beginning = fixed(0);
    let peak = fixed(5000);
    assert_ne!(beginning[0], peak[0], "the corona must pulse");
    assert_ne!(beginning[1], fixed(2600)[1], "sky glints must animate");
    assert_eq!(
        beginning[2], peak[2],
        "header animation must stay off the menu"
    );
    assert_eq!(beginning[0], fixed(10000)[0], "ten-second corona cycle");
    // Ordinary rendering still honors motion off after exercising the additive layers.
    assert_eq!(probe(&app), eclipse);
    app.shutdown().unwrap();
}
