#![cfg(feature = "test-input")]
mod support;
use blueglass_native::{
    app::App,
    ui::{Input, Page},
};
use std::path::PathBuf;
fn toggle(app: &mut App, index: usize) {
    app.ui.focus = index;
    app.input(Input::Confirm).unwrap();
}
#[test]
fn native_audio_settings_mute_real_channels_without_losing_volume_or_scene() {
    std::env::set_var("SDL_VIDEODRIVER", "dummy");
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let base = std::env::var_os("BG_TEST_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    let saves = support::fresh_saves("audio-settings");
    let mut app = App::new(base.join("local-data"), saves.clone()).unwrap();
    app.preferences.motion = false;
    app.ui.open(Page::Settings);
    app.input(Input::R).unwrap();
    app.input(Input::R).unwrap();
    app.ui.focus = 0;
    app.input(Input::Left).unwrap();
    let volumes = app.preferences.volume;
    let initial = app.media.test_mixer_volumes();
    assert!(initial.0 > 0 && initial.1.iter().all(|n| *n > 0));
    let path = app.root.join("audio/01.ogg");
    app.media.music(path.to_str().unwrap(), 0).unwrap();
    app.media.seek_music(6.0).unwrap();
    app.media.audio(2, 0.0);
    let vm = app.vm.state.clone();
    toggle(&mut app, 3);
    assert_eq!(
        app.media.test_mixer_volumes(),
        (0, [0; 5]),
        "Mute All must affect actual music, ambient and all effect channels"
    );
    assert_eq!(
        app.preferences.volume, volumes,
        "mute must not overwrite slider values"
    );
    assert!(app.media.music_paused());
    toggle(&mut app, 3);
    assert_eq!(app.media.test_mixer_volumes(), initial);
    toggle(&mut app, 4);
    let muted_music = app.media.test_mixer_volumes();
    assert_eq!(muted_music.0, 0);
    assert_eq!(muted_music.1, initial.1);
    toggle(&mut app, 4);
    toggle(&mut app, 5);
    let muted_sfx = app.media.test_mixer_volumes();
    assert_eq!(muted_sfx.0, initial.0);
    assert_eq!(muted_sfx.1, [0; 5]);
    toggle(&mut app, 5);
    assert_eq!(app.media.test_mixer_volumes(), initial);
    assert_eq!(app.vm.state, vm);
    assert!(app.media.music_paused());
    assert!(
        (app.media.music_position() - 6.0).abs() < 0.2,
        "mute does not restart BGM"
    );
    // The original Test SFX action uses ui_choice, not a story command.
    let old_audio = app.vm.state.audio.clone();
    app.media.audio(5, 0.0);
    toggle(&mut app, 6);
    assert!(
        (1..=4).any(|ch| app.media.test_channel_playing(ch)),
        "Test SFX must play a real UI sound"
    );
    assert_eq!(app.vm.state.audio, old_audio);
    app.render().unwrap();
    toggle(&mut app, 4);
    let document: blueglass_native::app::Preferences = blueglass_native::save::decode_document(
        "preferences-v1",
        &std::fs::read(saves.join("preferences.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(document).unwrap()["muted"],
        serde_json::json!([false, true, false])
    );
    let mut old = serde_json::to_value(&app.preferences).unwrap();
    old.as_object_mut().unwrap().remove("muted");
    let migrated: blueglass_native::app::Preferences = serde_json::from_value(old).unwrap();
    assert_eq!(
        serde_json::to_value(migrated).unwrap()["muted"],
        serde_json::json!([false, false, false])
    );
    app.shutdown().unwrap();
}
