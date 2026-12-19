#![cfg(all(feature = "media", feature = "test-input"))]
mod support;
use blueglass_native::{app::App, ui::Page};
use std::path::PathBuf;
#[test]
fn native_input_filters_repeat_maps_controller_and_freezes_on_focus_loss() {
    let next = |app: &App| {
        for _ in 0..8 {
            let code = app.media.poll().0;
            if code != 0 {
                return code;
            }
        }
        0
    };
    let next_vita = |app: &App| {
        for _ in 0..8 {
            let code = app.media.test_poll_vita(0);
            if code != 0 {
                return code;
            }
        }
        0
    };
    std::env::set_var("SDL_VIDEODRIVER", "dummy");
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let root = std::env::var_os("BG_TEST_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    let saves = support::fresh_saves("input");
    let mut app = App::new(root.join("local-data"), saves).unwrap();
    while app.media.poll().0 != 0 {}
    app.media.inject_event(0, 5, false);
    assert_eq!(app.media.poll().0, 5);
    app.media.inject_event(0, 5, true);
    assert_eq!(
        app.media.poll().0,
        0,
        "held confirm may not auto-activate multiple screens"
    );
    app.media.inject_event(0, 2, true);
    assert_eq!(app.media.poll().0, 2, "navigation repeats are allowed");
    app.media.inject_event(1, 0, false);
    assert_eq!(next(&app), 5, "controller A/Cross maps to lower face input");
    app.media.inject_event(1, 1, false);
    assert_eq!(
        next(&app),
        6,
        "controller B/Circle maps to right face input"
    );
    app.media.inject_event(1, 6, false);
    assert_eq!(next(&app), 7, "controller start maps to menu");
    // Vita reads sceCtrl first. SDL can queue that same physical button;
    // it must not become another navigation/confirm on the following frame.
    for (button, action) in [
        (7, 1),
        (8, 2),
        (9, 3),
        (10, 4),
        (0, 5),
        (1, 6),
        (6, 7),
        (2, 10),
        (4, 11),
        (3, 12),
    ] {
        app.media.inject_event(1, button, false);
        assert_eq!(app.media.test_poll_vita(action), action);
        for _ in 0..8 {
            assert_eq!(
                app.media.test_poll_vita(0),
                0,
                "SDL duplicate for native action {action}"
            );
        }
    }
    // Legitimate native presses and long-press repeats are not time-throttled.
    assert_eq!(app.media.test_poll_vita(2), 2);
    assert_eq!(app.media.test_poll_vita(2), 2);
    app.media.inject_event(2, 0, false);
    assert_eq!(next_vita(&app), 15, "Vita still handles focus loss");
    app.media.inject_event(2, 1, false);
    assert_eq!(next_vita(&app), 16, "Vita still handles focus restore");
    app.media.inject_event(1, 8, false);
    assert_eq!(
        next(&app),
        2,
        "desktop controller navigation remains available"
    );
    app.ui.reset(Page::Reading);
    app.media.inject_event(2, 0, false);
    for _ in 0..8 {
        app.poll().unwrap();
        if app.suspended() {
            break;
        }
    }
    assert!(app.suspended());
    let pc = app.vm.state.pc;
    app.media.inject_event(0, 5, false);
    app.poll().unwrap();
    app.update().unwrap();
    assert_eq!(pc, app.vm.state.pc);
    app.media.inject_event(2, 1, false);
    for _ in 0..8 {
        app.poll().unwrap();
        if !app.suspended() {
            break;
        }
    }
    assert!(!app.suspended());
    app.media
        .ambient(root.join("local-data/audio/se_02.ogg").to_str().unwrap())
        .unwrap();
    assert!(app.media.test_channel_playing(0));
    app.media.audio(5, 0.0);
    assert!(
        app.media.test_channel_playing(0),
        "stop SFX may not stop the independent ambient channel"
    );
    app.shutdown().unwrap();
}
