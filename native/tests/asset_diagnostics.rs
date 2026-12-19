#![cfg(feature = "test-input")]
mod support;
use blueglass_native::{
    app::App,
    ui::{Input, Page},
};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

#[test]
fn audit_is_incremental_cancellable_and_reports_every_bad_entry() {
    std::env::set_var("SDL_VIDEODRIVER", "dummy");
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let local = std::env::var_os("BG_TEST_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
        .join("local-data");
    let saves = support::fresh_saves("assets-ui");
    let mut app = App::new(local.clone(), saves.clone()).unwrap();
    let data = saves.join("fixture-data");
    std::fs::create_dir(&data).unwrap();
    std::fs::create_dir(data.join("gui")).unwrap();
    std::fs::copy(local.join("gui/menu.png"), data.join("gui/menu.png")).unwrap();
    let big = vec![42; 900_000];
    std::fs::write(data.join("large.bin"), &big).unwrap();
    std::fs::write(data.join("bad.bin"), b"bad").unwrap();
    std::fs::write(data.join("wrong-size.bin"), b"12345").unwrap();
    let item = |name: &str, bytes: &[u8]| serde_json::json!({"path":name,"bytes":bytes.len(),"sha256":format!("{:x}",Sha256::digest(bytes))});
    let manifest = serde_json::json!({"version":1,"files":[item("large.bin",&big),item("missing.bin",b"old"),item("bad.bin",b"old"),item("wrong-size.bin",b"old")]});
    std::fs::write(
        data.join("assets.json"),
        serde_json::to_vec(&manifest).unwrap(),
    )
    .unwrap();
    app.root = data.clone();
    app.ui.reset(Page::Extras);
    app.ui.open(Page::Data);
    app.input(Input::Confirm)
        .expect("a broken pack must not exit the app");
    assert_eq!(app.ui.page, Page::Data);
    assert!(app.status.is_empty());
    app.update().unwrap();
    assert_eq!(
        app.data_result(),
        None,
        "a 900KB file cannot be verified in one update"
    );
    app.input(Input::Back).unwrap(); // Cancel, not exit.
    assert_eq!(app.ui.page, Page::Data);
    app.input(Input::Back).unwrap();
    assert_eq!(app.ui.page, Page::Extras);
    app.ui.open(Page::Data);
    app.input(Input::Confirm).unwrap();
    for _ in 0..30 {
        app.update().unwrap();
    }
    assert_eq!(app.ui.page, Page::Data);
    assert_eq!(app.data_result(), Some((3, 4)));
    app.render().unwrap();
    assert_eq!(std::fs::read(data.join("bad.bin")).unwrap(), b"bad");
    assert!(!data.join("missing.bin").exists());
    if let Ok(screenshot) = std::env::var("BG_DATA_SCREENSHOT") {
        app.media.screenshot(&screenshot).unwrap();
    }
    let unsafe_manifest = serde_json::json!({"version":1,"files":[item("../outside", b"old")]});
    std::fs::write(
        data.join("assets.json"),
        serde_json::to_vec(&unsafe_manifest).unwrap(),
    )
    .unwrap();
    app.input(Input::Confirm).unwrap();
    app.update().unwrap();
    app.render().unwrap();
    assert_eq!(app.data_result(), None);
    assert!(blueglass_native::assets::Audit::open(&data).is_err());
    assert!(!saves.join("global.json").exists());
}
