#![cfg(feature = "test-input")]
mod support;
use blueglass_native::{
    app::App,
    ir::{Instruction, Op, Program, Value},
    ui::{Input, Page},
    vm::{Event, Vm},
};
use std::{collections::BTreeMap, path::PathBuf};

#[test]
fn optional_audio_gaps_never_abort_story_and_valid_tracks_still_start() {
    std::env::set_var("SDL_VIDEODRIVER", "dummy");
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let local = std::env::var_os("BG_TEST_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
        .join("local-data");
    let saves = support::fresh_saves("audio-gap");
    let data = saves.join("data");
    std::fs::create_dir(&data).unwrap();
    std::fs::create_dir(data.join("audio")).unwrap();
    std::fs::copy(local.join("story.json"), data.join("story.json")).unwrap();
    for entry in std::fs::read_dir(local.join("fonts")).unwrap() {
        let e = entry.unwrap();
        let target = data.join("fonts");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::copy(e.path(), target.join(e.file_name())).unwrap();
    }
    for name in ["01.ogg", "se_02.ogg", "se_03.ogg"] {
        std::fs::copy(
            local.join("audio").join(name),
            data.join("audio").join(name),
        )
        .unwrap();
    }
    for name in ["broken_ambient.ogg", "broken_effect.ogg"] {
        std::fs::write(data.join("audio").join(name), b"not an OGG").unwrap();
    }
    let bad = data.join("audio/02.ogg");
    std::fs::write(&bad, b"not an OGG").unwrap();
    let mut app = App::new(data.clone(), saves.clone()).unwrap();
    app.preferences.motion = false;
    let command = |name: &str, id: &str| Op::Command {
        name: name.into(),
        args: vec![blueglass_native::ir::Expr::Literal {
            value: Value::Text(id.into()),
        }],
        kwargs: BTreeMap::new(),
    };
    let text = |s: &str| Op::Text { text: s.into() };
    app.program = Program {
        version: 1,
        source_id: "optional-audio-fixture".into(),
        labels: BTreeMap::from([("start".into(), 0)]),
        defaults: BTreeMap::new(),
        metadata: serde_json::Value::Null,
        ops: vec![
            command("tsuki_play_bgm", "02"),
            text("no BGM"),
            command("tsuki_play_bgm", "01"),
            command("tsuki_play_ambient", "se_02"),
            command("tsuki_play_se", "se_03"),
            text("playing"),
            command("tsuki_play_bgm", "missing_music"),
            command("tsuki_play_bgm", "02"),
            command("tsuki_play_ambient", "missing_ambient"),
            command("tsuki_play_ambient", "broken_ambient"),
            command("tsuki_play_se", "broken_effect"),
            text("still playing"),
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
    app.advance()
        .expect("missing or invalid optional BGM may not terminate narration");
    assert!(matches!(app.wait, Some(Event::Text(_))));
    assert!(
        app.vm.state.audio.music.is_none(),
        "failed optional media must not poison resumable story state"
    );
    assert!(
        app.status.contains("02.ogg"),
        "report the failed track in the UI: {}",
        app.status
    );
    assert!(std::fs::read(&bad).unwrap().starts_with(b"not an OGG"));
    app.advance().unwrap();
    assert!(app.media.music_active() && app.media.test_channel_playing(0));
    app.media.seek_music(8.0).unwrap();
    app.advance().unwrap();
    assert!(app.media.music_active() && app.media.test_channel_playing(0));
    assert!(app.media.music_position() >= 7.99);
    assert_eq!(app.vm.state.audio.music.as_deref(), Some("01"));
    assert_eq!(app.vm.state.audio.ambient.as_deref(), Some("se_02"));
    assert!(app.status.contains("broken_effect.ogg"));
    assert_eq!(app.vm.state.audio.serial, 2);

    // Simulate an old save whose music file is no longer decodable. The
    // surviving ambient must be restored independently, and effects not replayed.
    let mut saved = app.vm.state.clone();
    saved.audio.music = Some("02".into());
    saved.audio.music_position = Some(1.0);
    std::fs::write(
        saves.join("quick.json"),
        blueglass_native::save::encode(&app.program, &saved, "fixture").unwrap(),
    )
    .unwrap();
    app.input(Input::QuickLoad).unwrap();
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.ui.page, Page::Reading);
    assert_eq!(app.vm.state.pc, saved.pc);
    assert!(app.status.contains("02.ogg"));
    assert!(!app.media.music_active());
    assert!(app.media.test_channel_playing(0));
    assert!((1..=4).all(|ch| !app.media.test_channel_playing(ch)));

    app.ui.reset(Page::Music);
    app.input(Input::Confirm).unwrap();
    assert!(app.media.music_active());
    app.ui.focus = 1;
    app.input(Input::Confirm).unwrap();
    assert!(app.status.contains("02.ogg"));
    assert!(app.media.music_active());
    assert_eq!(app.track, 0);
    // Original tsuki_bgm_path/tsuki_se_path prefer WAV, then FLAC, OGG, MP3.
    // An undecodable preferred file is reported; a lower-priority OGG must not
    // silently win just because it happens to decode.
    for extension in ["wav", "flac"] {
        let preferred = data.join(format!("audio/01.{extension}"));
        std::fs::write(&preferred, b"invalid preferred audio fixture").unwrap();
        app.ui.focus = 0;
        app.input(Input::Confirm).unwrap();
        assert!(
            app.status.contains(&format!("01.{extension}")),
            "preferred {extension} must be attempted before OGG: {}",
            app.status
        );
        assert!(
            app.media.music_active(),
            "failed replacement retains active OGG"
        );
        std::fs::remove_file(preferred).unwrap();
    }
    app.shutdown().unwrap();
}
