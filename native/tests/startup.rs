#![cfg(feature = "test-input")]
use blueglass_native::startup::{self, Action};
use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn missing_and_corrupt_data_are_diagnosed_without_creating_saves() {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir =
        std::env::temp_dir().join(format!("blueglass-startup-{}-{stamp}", std::process::id()));
    let data = dir.join("data");
    let saves = dir.join("must-not-exist");
    let diagnose = || match startup::open(data.clone(), saves.clone()) {
        Err(report) => report,
        Ok(_) => panic!("Invalid pack unexpectedly opened"),
    };
    let missing = diagnose();
    assert!(missing.details.iter().any(|s| s.contains("story.json")));
    assert!(missing.details.iter().any(|s| s.contains("bands-v1.bin")));
    assert!(!saves.exists());
    std::fs::create_dir_all(data.join("gui/transitions")).unwrap();
    for path in ["assets.json", "gui/title.png", "gui/menu.png"] {
        std::fs::write(data.join(path), b"fixture").unwrap();
    }
    std::fs::write(data.join("story.json"), b"bad story").unwrap();
    std::fs::write(data.join("gui/transitions/bands-v1.bin"), b"bad mask").unwrap();
    assert!(diagnose()
        .details
        .iter()
        .any(|s| s.contains("Invalid transition mask")));
    let mut valid = vec![0; 9848];
    valid[..8].copy_from_slice(b"BGMSK01\0");
    std::fs::write(data.join("gui/transitions/bands-v1.bin"), valid).unwrap();
    assert!(diagnose().details.iter().any(|s| s.contains("story.json")));
    assert!(!saves.exists());
    std::env::set_var("SDL_VIDEODRIVER", "dummy");
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let media = startup::DiagnosticMedia::new().unwrap();
    media.render(&missing, std::path::Path::new("ux0:data/blueglass-native"));
    if let Ok(screenshot) = std::env::var("BG_STARTUP_SCREENSHOT") {
        media.screenshot(&screenshot).unwrap();
    }
    assert!(
        media.lit_pixels(56, 70, 440, 38).unwrap() > 500,
        "headline is visible with no font or data files"
    );
    assert_eq!(startup::action(5, 0, 0), Action::Retry);
    assert_eq!(startup::action(6, 0, 0), Action::Exit);
    assert_eq!(startup::action(14, 60, 460), Action::Retry);
    assert_eq!(startup::action(14, 2, 2), Action::None);
    media.inject_confirm();
    assert_eq!(media.wait(&missing, &data), Action::Retry);
    drop(media);
    let local = std::env::var_os("BG_TEST_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
        .join("local-data");
    std::fs::create_dir_all(&saves).unwrap();
    let progress = saves.join("global.json");
    std::fs::write(&progress, b"invalid isolated progress").unwrap();
    let failure = match startup::open(local.clone(), saves.clone()) {
        Ok(_) => panic!("Invalid progress was silently accepted"),
        Err(report) => report,
    };
    assert!(failure.details.iter().any(|e| e.contains("global.json")));
    assert_eq!(
        std::fs::read(&progress).unwrap(),
        b"invalid isolated progress"
    );
    let clean_saves = dir.join("clean-saves");
    let app = startup::open(local, clean_saves).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(app.ui.page, blueglass_native::ui::Page::Title);
}
