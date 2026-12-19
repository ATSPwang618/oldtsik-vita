#![cfg(feature = "test-input")]
use blueglass_native::{
    app::App,
    save,
    ui::{save_rect, Input, Page},
    vm::RunState,
};
use std::{
    collections::VecDeque,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn bad_slots_do_not_close_menu_or_replace_current_progress() {
    std::env::set_var("SDL_VIDEODRIVER", "dummy");
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let root = std::env::var_os("BG_TEST_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
        .join("local-data");
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let saves =
        std::env::temp_dir().join(format!("blueglass-slots-{}-{stamp}", std::process::id()));
    let mut app = App::new(root, saves.clone()).unwrap();
    let before = app.vm.state.clone();
    let slot = saves.join("slot-002.json");
    app.ui.reset(Page::Load);
    app.ui.focus = 1;
    app.render().unwrap();
    let pixels = |app: &App| {
        let r = save_rect(1);
        (r.x + 170..r.x + r.w - 10)
            .flat_map(|x| {
                (r.y + 60..r.y + 86).map(move |y| app.media.test_output_rgb(x, y).unwrap())
            })
            .collect::<Vec<_>>()
    };
    let empty = pixels(&app);
    std::fs::write(&slot, b"invalid isolated save").unwrap();
    app.render().unwrap();
    assert_ne!(
        pixels(&app),
        empty,
        "unreadable card must not look like the empty label"
    );
    app.ui.reset(Page::Load);
    app.ui.focus = 1;
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.ui.page, Page::Confirm);
    app.input(Input::Confirm)
        .expect("bad slot should report in the UI, not abort");
    assert_eq!((app.ui.page, app.ui.focus), (Page::Load, 1));
    assert!(!app.status.is_empty());
    assert_eq!(app.vm.state, before);
    assert_eq!(std::fs::read(&slot).unwrap(), b"invalid isolated save");
    app.ui.reset(Page::Title);
    app.input(Input::Confirm)
        .expect("Continue must not abort on a corrupt newest slot");
    assert_eq!(app.ui.page, Page::Title);
    assert_eq!(app.vm.state, before);
    std::fs::write(saves.join("quick.json"), b"invalid isolated quick save").unwrap();
    app.ui.reset(Page::Reading);
    app.input(Input::QuickLoad).unwrap();
    app.input(Input::Confirm)
        .expect("quick load must also stay in the app");
    assert_eq!(app.ui.page, Page::Reading);
    assert_eq!(app.vm.state, before);

    let oversized = saves.join("slot-003.json");
    let f = std::fs::File::create(&oversized).unwrap();
    f.set_len(16 * 1024 * 1024 + 1).unwrap();
    drop(f);
    app.ui.reset(Page::Load);
    app.ui.focus = 2;
    app.input(Input::Confirm).unwrap();
    app.input(Input::Confirm).unwrap();
    assert!(app.status.contains("size limit"));
    assert_eq!(app.vm.state, before);
    let bad_text = RunState {
        page: vec!["{vspace=2147483647}bad".into()],
        ..before.clone()
    };
    assert!(save::decode(
        &app.program,
        &save::encode(&app.program, &bad_text, "Invalid space").unwrap()
    )
    .is_err());

    let history = VecDeque::from([RunState {
        pending_choice: Some(usize::MAX),
        ..before.clone()
    }]);
    let bytes =
        save::encode_with_history(&app.program, &before, &history, "Malformed rollback").unwrap();
    assert!(
        save::decode(&app.program, &bytes).is_err(),
        "reject a checksum-valid bad rollback target at load time"
    );
}
