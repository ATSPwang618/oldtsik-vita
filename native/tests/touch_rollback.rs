#![cfg(feature = "test-input")]
mod support;
use blueglass_native::{
    app::App,
    ui::{Input, Page},
};
use std::path::PathBuf;
#[test]
fn original_rollback_side_modes_gate_touch_and_swipe_only_in_reading() {
    std::env::set_var("SDL_VIDEODRIVER", "dummy");
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let root = std::env::var_os("BG_TEST_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
        .join("local-data");
    let mut app = App::new(root, support::fresh_saves("rollback-touch")).unwrap();
    app.program = blueglass_native::ir::Program {
        version: 1,
        source_id: "touch-rollback".into(),
        labels: [("start".into(), 0)].into(),
        defaults: Default::default(),
        metadata: serde_json::Value::Null,
        ops: vec![
            blueglass_native::ir::Instruction {
                file: "touch".into(),
                line: 1,
                op: blueglass_native::ir::Op::Text {
                    text: "first page".into(),
                },
            },
            blueglass_native::ir::Instruction {
                file: "touch".into(),
                line: 2,
                op: blueglass_native::ir::Op::Text {
                    text: "second page".into(),
                },
            },
            blueglass_native::ir::Instruction {
                file: "touch".into(),
                line: 3,
                op: blueglass_native::ir::Op::Text {
                    text: "third page".into(),
                },
            },
            blueglass_native::ir::Instruction {
                file: "touch".into(),
                line: 4,
                op: blueglass_native::ir::Op::End,
            },
        ],
    };
    app.vm = blueglass_native::vm::Vm::new(&app.program, "start").unwrap();
    app.preferences.motion = false;
    app.ui.reset(Page::Reading);
    app.advance().unwrap();
    app.reveal_text();
    app.input(Input::Confirm).unwrap();
    app.reveal_text();
    assert!(app.vm.state.page.last().unwrap().contains("second"));
    app.input(Input::Rollback).unwrap();
    assert!(app.vm.state.page.last().unwrap().contains("first"));
    assert!(!blueglass_native::platform::Media::classify_touch_delta(
        119, 0
    ));
    assert!(!blueglass_native::platform::Media::classify_touch_delta(
        120, 91
    ));
    assert!(blueglass_native::platform::Media::classify_touch_delta(
        120, 90
    ));
    app.preferences.touch_rollback = 1;
    assert!(app.touch_rollback(70));
    assert!(!app.touch_rollback(890));
    app.preferences.touch_rollback = 2;
    assert!(!app.touch_rollback(70));
    assert!(app.touch_rollback(890));
    app.reveal_text();
    app.input(Input::Confirm).unwrap();
    app.reveal_text();
    assert!(app.vm.state.page.last().unwrap().contains("second"));

    // SDL may queue initial focus/window events ahead of synthetic input.
    // Process a bounded frame batch so the gesture assertion observes the
    // injected event, not an unrelated lifecycle event.
    app.preferences.touch_rollback = 0;
    app.media.inject_swipe_right();
    for _ in 0..8 {
        app.poll().unwrap();
    }
    assert!(
        app.vm.state.page.last().unwrap().contains("second"),
        "disabled swipe must not rollback"
    );

    app.preferences.touch_rollback = 1;
    app.media.inject_swipe_right();
    for _ in 0..8 {
        app.poll().unwrap();
    }
    assert!(
        app.vm.state.page.last().unwrap().contains("first"),
        "rightward swipe rolls back when enabled"
    );
    assert!(app.touch_rollback(70) && !app.touch_rollback(890));
    app.ui.open(Page::Pause);
    assert!(!app.touch_rollback(890));
    // Exercise the real SDL tap -> App path, not only the side predicate.
    app.ui.reset(Page::Reading);
    app.vm = blueglass_native::vm::Vm::new(&app.program, "start").unwrap();
    app.advance().unwrap();
    app.reveal_text();
    app.input(Input::Confirm).unwrap();
    app.reveal_text();
    app.preferences.touch_rollback = 1;
    app.media.inject_tap(70, 200);
    for _ in 0..8 {
        app.poll().unwrap();
    }
    assert!(
        app.ui.page == Page::Reading && app.vm.state.page.last().unwrap().contains("first"),
        "enabled left-edge tap must roll back instead of advancing"
    );
    for (mode, x, should_rollback) in [
        (0, 70, false),
        (0, 890, false),
        (1, 70, true),
        (1, 95, true),
        (1, 96, false),
        (1, 890, false),
        (2, 70, false),
        (2, 863, false),
        (2, 864, true),
        (2, 890, true),
        (2, 959, true),
    ] {
        app.ui.reset(Page::Reading);
        app.vm = blueglass_native::vm::Vm::new(&app.program, "start").unwrap();
        app.advance().unwrap();
        app.reveal_text();
        app.input(Input::Confirm).unwrap();
        app.reveal_text();
        app.preferences.touch_rollback = mode;
        app.media.inject_tap(x, 200);
        for _ in 0..8 {
            app.poll().unwrap();
        }
        let expected = if should_rollback { "first" } else { "third" };
        assert!(
            app.vm.state.page.last().unwrap().contains(expected),
            "mode={mode}, x={x}: expected {expected}"
        );
    }
    let before = app.vm.state.clone();
    app.choices = vec!["pending choice".into()];
    app.preferences.touch_rollback = 1;
    assert!(!app.touch_rollback(70));
    app.media.inject_swipe_right();
    app.media.inject_tap(70, 200);
    for _ in 0..8 {
        app.poll().unwrap();
    }
    assert_eq!(
        app.vm.state, before,
        "choice prompts must ignore rollback gestures"
    );
    app.choices.clear();
    app.ui.open(Page::Pause);
    app.media.inject_swipe_right();
    for _ in 0..8 {
        app.poll().unwrap();
    }
    assert_eq!(app.vm.state, before, "menus must ignore rollback gestures");
    app.ui.open(Page::Settings);
    app.ui.tab = 3;
    app.ui.focus = 3;
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.ui.page, Page::Confirm);
    app.input(Input::Confirm).unwrap();
    assert_eq!(
        app.preferences.touch_rollback, 0,
        "restore defaults disables touch rollback"
    );
    let mut old = serde_json::to_value(&app.preferences).unwrap();
    old.as_object_mut().unwrap().remove("touch_rollback");
    let migrated: blueglass_native::app::Preferences = serde_json::from_value(old).unwrap();
    assert_eq!(
        migrated.touch_rollback, 0,
        "old preferences default to disabled"
    );
    app.shutdown().unwrap();
}

#[test]
fn one_vita_contact_emits_at_most_one_swipe_and_never_a_release_tap_after_it() {
    use blueglass_native::platform::Media;
    assert_eq!(Media::test_touch_sample(false, 0, 0, 0).0, 0);
    assert_eq!(Media::test_touch_sample(true, 7, 100, 200).0, 0);
    assert_eq!(Media::test_touch_sample(true, 7, 219, 200).0, 0);
    assert_eq!(Media::test_touch_sample(true, 7, 220, 200).0, 19);
    assert_eq!(Media::test_touch_sample(true, 7, 340, 200).0, 0);
    assert_eq!(
        Media::test_touch_sample(true, 7, 460, 200).0,
        0,
        "a held long swipe must not roll back repeatedly"
    );
    assert_eq!(
        Media::test_touch_sample(false, 0, 0, 0).0,
        0,
        "lifting a consumed swipe must not also advance text"
    );
    assert_eq!(Media::test_touch_sample(true, 8, 600, 210).0, 0);
    assert_eq!(Media::test_touch_sample(false, 0, 0, 0), (14, 600, 210));
    assert_eq!(Media::test_touch_sample(true, 9, 50, 210).0, 0);
    assert_eq!(Media::test_touch_sample(true, 10, 700, 210).0, 0);
    assert_eq!(
        Media::test_touch_sample(false, 0, 0, 0).0,
        0,
        "changing fingers without full release must not manufacture a tap or swipe"
    );
}
