#![cfg(all(feature = "media", feature = "test-input"))]
mod support;
use blueglass_native::{
    app::App,
    ir::{Instruction, Op, Program},
    platform::Media,
    ui::{Input, Page},
    ui_motion::{Frame, Style},
    vm::Vm,
};
use std::{collections::BTreeMap, path::PathBuf};
fn root() -> PathBuf {
    std::env::var_os("BG_TEST_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}
fn dummy() {
    std::env::set_var("SDL_VIDEODRIVER", "dummy");
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
}
static SDL: std::sync::Mutex<()> = std::sync::Mutex::new(());
#[test]
fn category_animation_keeps_header_and_single_footer_fixed_even_on_first_frame() {
    let _lock = SDL.lock().unwrap();
    dummy();
    let m = Media::new(root().join("local-data").to_str().unwrap()).unwrap();
    assert!(m.ui_begin(false, false));
    m.clear((240, 0, 0));
    m.ui_end(255, 0);
    assert!(m.ui_begin(true, false));
    m.clear((0, 240, 0));
    m.rect(0, 80, 960, 416, (0, 0, 240, 255));
    m.test_ui_end_frame(Frame {
        changed: true,
        alpha: 0,
        offset: 5,
        style: Style::Content,
    });
    assert_eq!(
        m.test_output_rgb(400, 30).unwrap(),
        [0, 240, 0],
        "new header is not ghosted with previous header"
    );
    assert_eq!(
        m.test_output_rgb(400, 520).unwrap(),
        [0, 240, 0],
        "single footer stays in place"
    );
    assert_eq!(
        m.test_output_rgb(400, 300).unwrap(),
        [240, 0, 0],
        "only content starts with the old frame"
    );
    assert!(m.ui_begin(false, false));
    m.clear((0, 240, 0));
    m.rect(0, 80, 960, 416, (0, 0, 240, 255));
    m.test_ui_end_frame(Frame {
        changed: false,
        alpha: 128,
        offset: 2,
        style: Style::Content,
    });
    assert_eq!(m.test_output_rgb(400, 30).unwrap(), [0, 240, 0]);
    assert_eq!(m.test_output_rgb(400, 520).unwrap(), [0, 240, 0]);
    let mid = m.test_output_rgb(400, 300).unwrap();
    assert!(mid[0] > 90 && mid[2] > 90, "{mid:?}");
}
#[test]
fn actual_reading_render_preserves_nvl_waits_background_and_settled_snapshots() {
    let _lock = SDL.lock().unwrap();
    dummy();
    let saves = support::fresh_saves("classic-reading-motion");
    let mut app = App::new(root().join("local-data"), saves).unwrap();
    app.program = Program {
        version: 1,
        source_id: "classic-motion-fixture".into(),
        labels: BTreeMap::from([("start".into(), 0)]),
        defaults: BTreeMap::new(),
        metadata: serde_json::Value::Null,
        ops: vec![
            Op::Text {
                text: "月夜之约".into(),
            },
            Op::Text {
                text: "在月光下等候".into(),
            },
            Op::Wait { seconds: None },
            Op::ClearPage,
            Op::Text {
                text: "新的夜晚".into(),
            },
            Op::End,
        ]
        .into_iter()
        .map(|op| Instruction {
            file: "fixture".into(),
            line: 1,
            op,
        })
        .collect(),
    };
    app.vm = Vm::new(&app.program, "start").unwrap();
    app.vm.state.stage.kind = "solid".into();
    app.vm.state.stage.name = "#102030".into();
    app.ui.reset(Page::Reading);
    app.preferences.motion = true;
    app.preferences.ctc = false;
    app.advance().unwrap();
    app.reveal_text();
    app.render_at(100).unwrap();
    app.advance().unwrap();
    app.reveal_text();
    let state = app.vm.state.clone();
    app.render_at(200).unwrap();
    let sample_text = |app: &App| -> Vec<[u8; 3]> {
        (72..109)
            .flat_map(|y| (142..820).map(move |x| (x, y)))
            .map(|(x, y)| app.media.test_output_rgb(x, y).unwrap())
            .collect()
    };
    let previous_start = sample_text(&app);
    let background = app.media.test_output_rgb(820, 470).unwrap();
    app.media
        .screenshot(app.saves.join("reading-start.png").to_str().unwrap())
        .unwrap();
    app.render_at(290).unwrap();
    app.render_at(380).unwrap();
    let previous_end = sample_text(&app);
    assert_ne!(
        previous_start, previous_end,
        "actual previous text pixels must fade to 50%, not just the model"
    );
    app.preferences.motion = false;
    app.render_at(390).unwrap();
    assert_eq!(
        previous_end,
        sample_text(&app),
        "settled animation must match established static text appearance"
    );
    app.preferences.motion = true;

    assert_eq!(
        background,
        app.media.test_output_rgb(820, 470).unwrap(),
        "text animation must not move or fade background"
    );
    assert_eq!(
        state, app.vm.state,
        "render motion cannot advance script/waits"
    );
    app.input(Input::Confirm).unwrap();
    assert!(matches!(
        app.wait,
        Some(blueglass_native::vm::Event::Wait(None))
    ));
    // An audio/script wait moves the VM counter but isn't a new paragraph.
    app.render_at(400).unwrap();
    let rgb = app.media.test_output_rgb(148, 97).unwrap();
    app.render_at(500).unwrap();
    assert_eq!(rgb, app.media.test_output_rgb(148, 97).unwrap());
    app.input(Input::QuickSave).unwrap();
    app.input(Input::QuickLoad).unwrap();
    app.input(Input::Confirm).unwrap();
    assert!(matches!(
        app.wait,
        Some(blueglass_native::vm::Event::Wait(None))
    ));
    app.render_at(600).unwrap();
    let restored = app.vm.state.clone();
    app.render_at(820).unwrap();
    assert_eq!(restored, app.vm.state);
    app.shutdown().unwrap();
}
