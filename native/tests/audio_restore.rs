#![cfg(all(feature = "media", feature = "test-input"))]
mod support;
use blueglass_native::{
    app::App,
    ir::*,
    ui::{Input, Page},
    vm::Vm,
};
use std::{collections::BTreeMap, path::PathBuf};
fn command(name: &str, id: &str) -> Op {
    Op::Command {
        name: name.into(),
        args: vec![Expr::Literal {
            value: Value::Text(id.into()),
        }],
        kwargs: BTreeMap::new(),
    }
}
#[test]
fn restoring_native_save_must_not_replay_historical_one_shots() {
    std::env::set_var("SDL_VIDEODRIVER", "dummy");
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let root = std::env::var_os("BG_TEST_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    let saves = support::fresh_saves("audio");
    let mut app = App::new(root.join("local-data"), saves).unwrap();
    let ops = vec![
        command("tsuki_play_bgm", "01"),
        command("tsuki_play_ambient", "se_02"),
        command("tsuki_play_se", "se_03"),
        Op::Text { text: "A".into() },
        Op::Text { text: "B".into() },
        Op::End,
    ];
    app.program = Program {
        version: 1,
        source_id: "audio-test-v1".into(),
        labels: BTreeMap::from([("start".into(), 0)]),
        defaults: BTreeMap::new(),
        metadata: serde_json::Value::Null,
        ops: ops
            .into_iter()
            .map(|op| Instruction {
                file: "audio-fixture".into(),
                line: 1,
                op,
            })
            .collect(),
    };
    app.vm = Vm::new(&app.program, "start").unwrap();
    app.ui.reset(Page::Reading);
    app.advance().unwrap();
    app.media.seek_music(2.25).unwrap();
    app.media.delay(120);
    app.input(Input::QuickSave).unwrap();
    let saved = blueglass_native::save::decode(
        &app.program,
        &std::fs::read(app.saves.join("quick.json")).unwrap(),
    )
    .unwrap();
    let position = saved.state.audio.music_position.unwrap();
    let ambient = saved.state.audio.ambient_position.unwrap();
    assert!(
        (2.15..2.8).contains(&position),
        "saved actual BGM position {position}"
    );
    assert!(ambient >= 0.0);
    app.media.seek_music(12.0).unwrap();

    app.media.audio(5, 0.0);
    assert!((1..=4).all(|ch| !app.media.test_channel_playing(ch)));
    app.input(Input::QuickLoad).unwrap();
    app.input(Input::Confirm).unwrap();
    assert!(
        (1..=4).all(|ch| !app.media.test_channel_playing(ch)),
        "load must not replay historical effects"
    );
    assert!(
        app.media.test_channel_playing(0),
        "looping ambient must resume"
    );
    assert!(
        (app.media.music_position() - position).abs() < 0.2,
        "restore must seek even when loading the same current track"
    );
    assert!(
        (app.media.ambient_position() - ambient).abs() < 0.2,
        "ambient PCM loop position restored"
    );
    app.media.delay(80);
    app.advance().unwrap(); // B snapshot records its own positions
    let second = app.vm.state.audio.music_position.unwrap();
    app.input(Input::Left).unwrap();
    let rollback = app.vm.state.audio.music_position.unwrap();
    assert!(
        rollback < second,
        "rollback restores earlier dialogue audio checkpoint"
    );
    assert!((app.media.music_position() - rollback).abs() < 0.2);
    assert!(
        (1..=4).all(|ch| !app.media.test_channel_playing(ch)),
        "rollback may not replay historical effects"
    );
    let paused = app.media.ambient_position();
    app.media.audio(6, 0.0);
    app.media.audio(2, 0.0);
    app.media.delay(150);
    assert!(
        (app.media.ambient_position() - paused).abs() < 0.04,
        "suspend clock freezes ambient offset"
    );
    app.media.audio(7, 0.0);
    app.media.audio(3, 0.0);
    app.media.ambient_fade("", 500).unwrap();
    app.media.music("", 500).unwrap();
    assert_eq!(
        app.media.test_fading(),
        (1, 1),
        "SDL mixer receives actual fade-out requests"
    );
    app.media.delay(650);
    assert!(!app.media.test_channel_playing(0));
    app.media
        .ambient_fade(
            root.join("local-data/audio/se_02.ogg").to_str().unwrap(),
            400,
        )
        .unwrap();
    app.media
        .music(root.join("local-data/audio/01.ogg").to_str().unwrap(), 400)
        .unwrap();
    assert_eq!(
        app.media.test_fading(),
        (2, 2),
        "SDL mixer receives actual fade-in requests"
    );
    assert!(app.media.seek_music(f64::NAN).is_err());
    assert!(app.media.seek_music(-1.0).is_err());
    app.media.music("", 0).unwrap();
    assert!(
        app.media.seek_music(1.0).is_err(),
        "music-room seek without track is explicit error"
    );
    app.ui.reset(Page::Music);
    app.ui.focus = 14;
    app.input(Input::Right)
        .expect("seek without a track must not leave the music room");
    assert_eq!(app.ui.page, Page::Music);
    assert!(app.status.contains("No music track"));
    app.ui.focus = 0;
    app.input(Input::Confirm).unwrap();
    app.ui.focus = 14;
    app.input(Input::Right).unwrap();
    assert!(
        app.status.is_empty(),
        "successful retry clears the seek error"
    );
    // Original one-shots choose a free channel before round-robin replacement.
    app.media.audio(5, 0.0);
    let effect = root.join("local-data/audio/se_02.ogg");
    for _ in 0..4 {
        app.media.effect(effect.to_str().unwrap()).unwrap();
    }
    assert!((1..=4).all(|ch| app.media.test_channel_playing(ch)));
    app.media.test_halt_channel(3);
    app.media.effect(effect.to_str().unwrap()).unwrap();
    assert!(
        app.media.test_channel_playing(3),
        "free channel must be reused before clipping an occupied channel"
    );
    // Rotating bounded PCM must be reversible with no accumulated sample corruption.
    let ambient_path = root.join("local-data/audio/se_02.ogg");
    app.media
        .restore_loops("", ambient_path.to_str().unwrap(), None, Some(0.0))
        .unwrap();
    let prefix = app.media.test_ambient_prefix();
    app.media
        .restore_loops("", ambient_path.to_str().unwrap(), None, Some(0.37))
        .unwrap();
    assert_ne!(
        prefix,
        app.media.test_ambient_prefix(),
        "restored position changes actual PCM, not just a timer"
    );
    app.media
        .restore_loops("", ambient_path.to_str().unwrap(), None, Some(0.0))
        .unwrap();
    assert_eq!(prefix, app.media.test_ambient_prefix());
    app.ui.reset(Page::Music);
    app.ui.focus = 0;
    app.input(Input::Confirm).unwrap();
    app.ui.focus = 10;
    app.input(Input::Confirm).unwrap();
    assert!(app.media.test_music_paused());
    assert!(app
        .media
        .music_duration()
        .is_some_and(|seconds| seconds > 10.0));
    app.render().unwrap();
    let cover_samples = |app: &App| {
        [(718, 153), (743, 183), (775, 204)].map(|(x, y)| app.media.test_output_rgb(x, y).unwrap())
    };
    let actual_cover = cover_samples(&app);
    app.media
        .image(
            &root.join("local-data/gui/title.png").to_string_lossy(),
            672,
            111,
            142,
            142,
            255,
            2,
        )
        .unwrap();
    assert_eq!(
        actual_cover,
        cover_samples(&app),
        "right pane draws the existing moon artwork as its cover"
    );
    app.music_touch(665, 475).unwrap();
    assert_eq!(app.ui.focus, 15);
    assert!((18..=21).contains(&app.preferences.volume[1]));
    app.music_touch(742, 356).unwrap();
    assert_eq!(app.ui.focus, 14);
    let duration = app.media.music_duration().unwrap();
    assert!((app.media.music_position() - duration * 0.5).abs() < 1.0);
    app.media.inject_event(2, 0, false);
    for _ in 0..8 {
        app.poll().unwrap();
        if app.suspended() {
            break;
        }
    }
    assert!(app.suspended());
    app.media.inject_event(2, 1, false);
    for _ in 0..8 {
        app.poll().unwrap();
        if !app.suspended() {
            break;
        }
    }
    assert!(!app.suspended());
    assert!(
        app.media.test_music_paused(),
        "focus resume must preserve music-room manual pause"
    );
    app.music_touch(713, 415).unwrap();
    assert!(
        !app.media.test_music_paused(),
        "the central icon resumes playback"
    );
    let track = app.track;
    app.music_touch(852, 415).unwrap();
    assert_eq!(app.track, (track + 1) % 10);
    app.music_touch(636, 415).unwrap();
    assert_eq!(app.track, track);
    app.music_touch(782, 415).unwrap();
    assert!(
        !app.media.music_active(),
        "the separate stop icon still stops playback"
    );
    app.media.audio(5, 0.0);
    app.media.ambient_fade("", 0).unwrap();
}
