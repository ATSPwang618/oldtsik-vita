use blueglass_native::{
    audio,
    ir::*,
    vm::{Event, Vm},
};
use std::collections::BTreeMap;
fn program(commands: Vec<(&str, Vec<Value>)>) -> Program {
    Program {
        version: 1,
        source_id: "audio-model-v1".into(),
        labels: BTreeMap::from([("start".into(), 0)]),
        defaults: BTreeMap::new(),
        metadata: serde_json::Value::Null,
        ops: commands
            .into_iter()
            .map(|(name, args)| Instruction {
                file: "audio-fixture".into(),
                line: 1,
                op: Op::Command {
                    name: name.into(),
                    args: args
                        .into_iter()
                        .map(|value| Expr::Literal { value })
                        .collect(),
                    kwargs: BTreeMap::new(),
                },
            })
            .chain([Instruction {
                file: "audio-fixture".into(),
                line: 1,
                op: Op::End,
            }])
            .collect(),
    }
}
#[test]
fn source_audio_fade_defaults_and_explicit_durations_are_retained() {
    let p = program(vec![
        ("tsuki_play_bgm", vec![Value::Text("01".into())]),
        ("tsuki_play_ambient", vec![Value::Text("se_02".into())]),
        ("stop_music", vec![Value::Number(1.7)]),
        ("stop_ambient", vec![Value::Number(0.8)]),
    ]);
    let mut vm = Vm::new(&p, "start").unwrap();
    assert_eq!(vm.run(&p).unwrap(), Event::Audio);
    assert_eq!(vm.state.audio.music_fade_ms, 1200);
    vm.run(&p).unwrap();
    assert_eq!(vm.state.audio.ambient_fade_ms, 500);
    vm.run(&p).unwrap();
    assert_eq!(vm.state.audio.music_fade_ms, 1700);
    assert!(vm.state.audio.music.is_none());
    vm.run(&p).unwrap();
    assert_eq!(vm.state.audio.ambient_fade_ms, 800);
    assert!(vm.state.audio.ambient.is_none());
    let p = program(vec![
        (
            "tsuki_play_bgm",
            vec![Value::Text("se_01".into()), Value::Number(0.25)],
        ),
        ("tsuki_stop_wave", vec![Value::Number(0.75)]),
    ]);
    let mut vm = Vm::new(&p, "start").unwrap();
    vm.run(&p).unwrap();
    assert_eq!(vm.state.audio.music_fade_ms, 250);
    vm.run(&p).unwrap();
    assert_eq!(vm.state.audio.music_fade_ms, 750);
    assert_eq!(vm.state.audio.ambient_fade_ms, 750);
    assert!(vm.state.audio.music.is_none());
}
#[test]
fn saved_audio_position_roundtrips_and_rejects_invalid_or_orphan_offsets() {
    let p = program(vec![]);
    let mut vm = Vm::new(&p, "start").unwrap();
    vm.state.audio.music = Some("01".into());
    vm.state.audio.music_position = Some(12.25);
    let bytes = blueglass_native::save::encode(&p, &vm.state, "audio").unwrap();
    let s = blueglass_native::save::decode(&p, &bytes).unwrap();
    assert_eq!(s.state.audio.music_position, Some(12.25));
    for position in [-1.0, 86401.0] {
        vm.state.audio.music_position = Some(position);
        let bytes = blueglass_native::save::encode(&p, &vm.state, "audio").unwrap();
        assert!(blueglass_native::save::decode(&p, &bytes).is_err());
    }
    vm.state.audio.music_position = Some(1.0);
    vm.state.audio.music = None;
    assert!(audio::validate(&vm.state.audio).is_err());
    vm.state.audio.music = Some("../escape".into());
    assert!(audio::validate(&vm.state.audio).is_err());
    vm.state.audio.music = Some("01".into());
    vm.state.audio.music_position = Some(f64::NAN);
    assert!(audio::validate(&vm.state.audio).is_err());
}
#[test]
fn invalid_audio_durations_fail_and_old_audio_states_default_positions() {
    for duration in [-1.0, f64::NAN, f64::INFINITY, 86401.0] {
        assert!(audio::fade_ms(duration).is_err());
    }
    let p = program(vec![("stop_music", vec![Value::Number(-1.0)])]);
    assert!(p.validate().is_err());
    let old: blueglass_native::vm::Audio =
        serde_json::from_str(r#"{"music":"01","ambient":null,"effects":[],"serial":0}"#).unwrap();
    assert!(old.music_position.is_none());
    assert_eq!(old.music_fade_ms, 0);
    assert!(audio::validate(&old).is_ok());
}
