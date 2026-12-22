#![cfg(feature = "test-input")]
mod support;
use blueglass_native::{
    app::App,
    ir::{Expr, Instruction, Op, Program, Value},
    ui::{Input, Page},
    vm::Vm,
};
use std::{collections::BTreeMap, path::PathBuf};
fn text(s: &str) -> Op {
    Op::Text { text: s.into() }
}
fn command(name: &str, id: &str) -> Op {
    Op::Command {
        name: name.into(),
        args: vec![Expr::Literal {
            value: Value::Text(id.into()),
        }],
        kwargs: BTreeMap::new(),
    }
}
fn enter(app: &mut App) {
    app.input(Input::Start).unwrap();
    assert_eq!(app.ui.page, Page::Pause);
    // Exercise suspended-scene audio restoration independently of menu exposure.
    app.test_open_music();
    assert_eq!(app.ui.page, Page::Music);
}
#[test]
fn title_theme_is_isolated_and_gameplay_audition_restores_scene_audio() {
    std::env::set_var("SDL_VIDEODRIVER", "dummy");
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let root = std::env::var_os("BG_TEST_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
        .join("local-data");
    let mut app = App::new(root, support::fresh_saves("music-session")).unwrap();
    app.preferences.motion = false;
    let title_theme = app
        .media
        .music_path()
        .expect("title starts music on launch");
    assert!(title_theme.replace('\\', "/").ends_with("/audio/08.ogg"));
    assert!(
        app.vm.state.audio.music.is_none(),
        "title track is not saved as story BGM"
    );
    app.program = Program {
        version: 1,
        source_id: "music-session".into(),
        defaults: BTreeMap::new(),
        labels: BTreeMap::from([("start".into(), 0)]),
        metadata: serde_json::Value::Null,
        ops: vec![
            command("tsuki_play_bgm", "01"),
            command("tsuki_play_ambient", "se_02"),
            text("story audio"),
            text("after audition"),
            Op::End,
        ]
        .into_iter()
        .enumerate()
        .map(|(i, op)| Instruction {
            file: "fixture".into(),
            line: i + 1,
            op,
        })
        .collect(),
    };
    app.vm = Vm::new(&app.program, "start").unwrap();
    app.ui.reset(Page::Reading);
    app.advance().unwrap();
    let story_path = app.media.music_path().unwrap();
    for (music_paused, ambient_paused) in
        [(false, false), (true, false), (false, true), (true, true)]
    {
        app.ui.reset(Page::Reading);
        app.media.music(&story_path, 0).unwrap();
        app.media.audio(if music_paused { 2 } else { 3 }, 0.0);
        app.media.pause_ambient(ambient_paused);
        let original_state = app.vm.state.clone();
        enter(&mut app);
        assert!(
            app.media.ambient_paused(),
            "audition pauses only the ambient loop"
        );
        let ambient = app.media.ambient_position();
        app.media.delay(80);
        assert!((app.media.ambient_position() - ambient).abs() < 0.04);
        app.ui.focus = 1;
        app.input(Input::Confirm).unwrap();
        assert_ne!(app.media.music_path().unwrap(), story_path);
        app.ui.focus = 10;
        app.input(Input::Confirm).unwrap();
        assert!(app.media.music_paused());
        app.input(Input::Back).unwrap();
        assert_eq!(app.ui.page, Page::Pause);
        assert_eq!(app.ui.focus, 0);
        assert_eq!(app.media.music_path().as_deref(), Some(story_path.as_str()));
        assert_eq!(app.media.music_paused(), music_paused);
        assert_eq!(app.media.ambient_paused(), ambient_paused);
        assert_eq!(
            app.vm.state, original_state,
            "audition must not edit script audio/save state"
        );
        app.input(Input::Back).unwrap();
        assert_eq!(app.ui.page, Page::Reading);
    }
    // Same-track audition should not rewind, even if the user pauses it.
    app.media.audio(3, 0.0);
    app.media.pause_ambient(false);
    app.media.seek_music(5.0).unwrap();
    enter(&mut app);
    app.input(Input::Confirm).unwrap();
    app.input(Input::Back).unwrap();
    assert!(
        app.media.music_position() > 4.9,
        "same-track session must not restart the loop"
    );
    app.input(Input::Back).unwrap();
    // A silent scene must not inherit a preview track on return.
    app.media.music("", 0).unwrap();
    enter(&mut app);
    app.input(Input::Confirm).unwrap();
    app.input(Input::Back).unwrap();
    assert!(
        !app.media.music_active(),
        "no old BGM: audition is stopped on exit"
    );
    app.media.music("", 0).unwrap();
    app.media.pause_ambient(false);
    app.ui.reset(Page::Title);
    app.ui.focus = 5;
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.ui.page, Page::Music);
    app.ui.focus = 1;
    app.input(Input::Confirm).unwrap();
    let title_preview = app.media.music_path();
    app.input(Input::Back).unwrap();
    assert_eq!(app.ui.page, Page::Title);
    assert_ne!(title_preview.as_deref(), Some(title_theme.as_str()));
    assert_eq!(
        app.media.music_path().as_deref(),
        Some(title_theme.as_str())
    );
    // Loading while auditioning replaces the scene, rather than restoring a stale snapshot.
    app.ui.reset(Page::Reading);
    app.media.music(&story_path, 0).unwrap();
    app.media.pause_ambient(false);
    app.input(Input::QuickSave).unwrap();
    enter(&mut app);
    app.ui.focus = 1;
    app.input(Input::Confirm).unwrap();
    app.input(Input::QuickLoad).unwrap();
    app.input(Input::Back).unwrap();
    assert_eq!(app.ui.page, Page::Music, "cancel load returns to audition");
    let quick = app.saves.join("quick.json");
    let saved_bytes = std::fs::read(&quick).unwrap();
    std::fs::write(&quick, b"invalid test save").unwrap();
    app.input(Input::QuickLoad).unwrap();
    app.input(Input::Confirm).unwrap();
    assert_eq!(
        app.ui.page,
        Page::Music,
        "failed load must preserve the audition session"
    );
    app.input(Input::Back).unwrap();
    assert_eq!(app.media.music_path().as_deref(), Some(story_path.as_str()));
    app.input(Input::Back).unwrap();
    std::fs::write(&quick, saved_bytes).unwrap();
    enter(&mut app);
    app.ui.focus = 1;
    app.input(Input::Confirm).unwrap();
    app.input(Input::QuickLoad).unwrap();
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.ui.page, Page::Reading);
    assert_eq!(app.media.music_path().as_deref(), Some(story_path.as_str()));
    assert!(!app.media.ambient_paused());
    app.media.music("", 0).unwrap();
    enter(&mut app);
    app.input(Input::Confirm).unwrap();
    app.input(Input::Back).unwrap();
    assert!(
        !app.media.music_active(),
        "loaded scene must not revive an older snapshot"
    );
    app.input(Input::Back).unwrap();

    // The removed duplicates remain reachable from title extras.
    for (focus, page) in [
        (1, Page::Gallery),
        (2, Page::Music),
        (4, Page::Help),
        (5, Page::About),
        (6, Page::Data),
    ] {
        app.ui.reset(Page::Title);
        app.input(Input::L).unwrap();
        for _ in 0..focus {
            app.input(Input::Down).unwrap();
        }
        app.render().unwrap();
        app.input(Input::Confirm).unwrap();
        assert_eq!(app.ui.page, page);
        app.input(Input::Back).unwrap();
        assert_eq!(app.ui.page, Page::Extras);
        assert_eq!(app.ui.focus, focus);
    }

    let base = std::env::var_os("BG_TEST_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    let reference_path = base.join("validation/music-session-reference.json");
    let reference: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&reference_path).unwrap()).unwrap();
    assert_eq!(reference["save_persistent"], false);
    use sha2::{Digest, Sha256};
    let source = base
        .parent()
        .unwrap()
        .join("old-game/BlueGlassHD-2.2.1-win/game/ui/music_room.rpy");
    assert_eq!(
        reference["source_sha256"]["ui/music_room.rpy"],
        format!("{:x}", Sha256::digest(std::fs::read(source).unwrap()))
    );
    let cases = reference["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 48);
    let mut observed = Vec::new();
    for case in cases {
        app.media.music("", 0).unwrap();
        app.media.audio(3, 0.0);
        app.media.pause_ambient(false);
        let main = case["main_menu"].as_bool().unwrap();
        if case["saved_music"].is_string() {
            app.media.music(&story_path, 0).unwrap();
        }
        app.media.audio(
            if case["music_paused"].as_bool().unwrap() {
                2
            } else {
                3
            },
            0.0,
        );
        app.media
            .pause_ambient(case["ambient_paused"].as_bool().unwrap());
        if main {
            app.ui.reset(Page::Title);
            app.ui.focus = 5;
            app.input(Input::Confirm).unwrap();
        } else {
            app.ui.reset(Page::Reading);
            enter(&mut app);
        }
        let during = app.media.ambient_paused();
        if let Some(preview) = case["preview"].as_str() {
            app.ui.focus = if preview.ends_with("01.ogg") { 0 } else { 1 };
            app.input(Input::Confirm).unwrap();
            app.ui.focus = 10;
            app.input(Input::Confirm).unwrap();
            assert!(app.media.music_paused());
        } else {
            app.ui.focus = 13;
            app.input(Input::Confirm).unwrap();
        }
        app.input(Input::Back).unwrap();
        let music = app.media.music_path().map(|path| {
            format!(
                "audio/{}",
                std::path::Path::new(&path)
                    .file_name()
                    .unwrap()
                    .to_str()
                    .unwrap()
            )
        });
        let after = serde_json::json!({"music":music,"music_paused":app.media.music_paused(),"ambient_paused":app.media.ambient_paused()});
        if main {
            // Deliberate UI policy change: title always owns a fresh default theme.
            assert_eq!(
                after,
                serde_json::json!({"music":"audio/08.ogg", "music_paused":false, "ambient_paused":false}),
                "{case}"
            );
        } else {
            assert_eq!(
                during,
                case["during_ambient_paused"].as_bool().unwrap(),
                "{case}"
            );
            assert_eq!(after, case["after"], "{case}");
        }
        observed.push(serde_json::json!({"during_ambient_paused":during,"after":after}));
    }
    let report = serde_json::json!({"cases":observed.len(),"differences":[],"observed":observed,
        "source_sha256":reference["source_sha256"],"reference_runtime":reference["runtime"],
        "scope":"48 controlled cases: story sessions compare with the original; title sessions expect the new track 08 policy. Queue implementation, audible fade timing and Vita hardware not compared."});
    let report_name = if cfg!(windows) {
        "windows-music-session-comparison.json"
    } else {
        "linux-music-session-comparison.json"
    };
    std::fs::write(
        base.join("validation").join(report_name),
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
    app.media.audio(3, 0.0);
    app.media.pause_ambient(false);
    app.shutdown().unwrap();
    // Return from a live scene, including a manually paused track and an ambient loop.
    app.ui.reset(Page::Reading);
    app.media.music(&story_path, 0).unwrap();
    app.media.audio(2, 0.0);
    let ambient = app.root.join("audio/se_02.ogg");
    app.media.ambient(ambient.to_str().unwrap()).unwrap();
    let scene_audio = app.vm.state.audio.clone();
    app.input(Input::Start).unwrap();
    for _ in 0..7 {
        app.input(Input::Down).unwrap();
    }
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.ui.page, Page::Confirm);
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.ui.page, Page::Title);
    assert_eq!(
        app.media.music_path().as_deref(),
        Some(title_theme.as_str())
    );
    assert!(!app.media.music_paused() && !app.media.test_channel_playing(0));
    assert_eq!(
        app.vm.state.audio, scene_audio,
        "title playback must not overwrite VM audio"
    );
}
