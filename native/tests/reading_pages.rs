#![cfg(feature = "media")]
mod support;
use blueglass_native::{
    app::App,
    ir::*,
    ui::{Input, Page},
    vm::Vm,
};
use std::{collections::BTreeMap, path::PathBuf};
fn program(ops: Vec<Op>) -> Program {
    Program {
        version: 1,
        source_id: "restore-regression-v1".into(),
        labels: BTreeMap::from([("start".into(), 0)]),
        defaults: BTreeMap::new(),
        metadata: serde_json::Value::Null,
        ops: ops
            .into_iter()
            .map(|op| Instruction {
                file: "fixture.rpy".into(),
                line: 1,
                op,
            })
            .collect(),
    }
}
#[test]
fn continuation_stays_on_visible_screen_and_auto_respects_script_wait() {
    std::env::set_var("SDL_VIDEODRIVER", "dummy");
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let root = std::env::var_os("BG_TEST_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    let saves = support::fresh_saves("pages");
    let mut app = App::new(root.join("local-data"), saves).unwrap();
    let text = |s: &str| Op::Text { text: s.to_owned() };
    let mut ops = vec![text("月"); 25];
    ops.extend([
        Op::Wait { seconds: None },
        Op::ClearPage,
        text("次の幕"),
        Op::End,
    ]);
    app.program = program(ops);
    app.vm = Vm::new(&app.program, "start").unwrap();
    app.ui.reset(Page::Reading);
    app.preferences.font_size = 24;
    app.preferences.line_gap = 4; // deterministic 15 rows at the fixture size

    for _ in 0..25 {
        app.advance().unwrap();
    }
    assert_eq!(
        app.read_page, 1,
        "the 25th NVL paragraph begins on screen two"
    );
    app.reveal_text();
    app.input(Input::Right).unwrap();
    assert_eq!(
        app.read_page, 1,
        "page shortcut cannot walk beyond the last page"
    );
    app.input(Input::Confirm).unwrap();
    assert!(matches!(
        app.wait,
        Some(blueglass_native::vm::Event::Wait(None))
    ));
    assert_eq!(
        app.read_page, 1,
        "manual pause keeps the last visible screen"
    );
    app.auto = true;
    app.next_at = 0;
    app.update().unwrap();
    assert!(
        matches!(app.wait, Some(blueglass_native::vm::Event::Wait(None))),
        "auto cannot acknowledge a manual script pause"
    );
    app.input(Input::Confirm).unwrap();
    assert_eq!(
        app.read_page, 0,
        "a real NVL clear returns to the first screen"
    );
    // A single paragraph can span more than one viewport. A screen-end wait
    // must be released before advancing; the next screen gets its own reveal.
    let long = (0..15).map(|_| "月\n").collect::<String>() + "{w}夜\n石";
    app.program = program(vec![text(&long), text("續"), Op::End]);
    app.vm = Vm::new(&app.program, "start").unwrap();
    app.auto = false;
    app.advance().unwrap();
    app.input(Input::Confirm).unwrap();
    app.input(Input::R).unwrap();
    assert_eq!(app.read_page, 0, "shoulder cannot bypass the inline wait");
    app.auto = true;
    app.next_at = 0;
    app.update().unwrap();
    assert_eq!(app.read_page, 0);
    app.skip = true;
    app.preferences.skip_unseen = true;
    app.update().unwrap();
    assert_eq!(app.read_page, 0, "skip also respects manual inline waits");
    app.skip = false;
    app.input(Input::Confirm).unwrap();
    app.next_at = 0;
    app.update().unwrap();
    assert_eq!(
        app.read_page, 1,
        "auto advances a screen after the wait is released"
    );
    assert_eq!(
        app.vm.state.pc, 1,
        "a screen turn does not advance the script"
    );
    app.input(Input::L).unwrap();
    assert_eq!(app.read_page, 0, "L browses without changing VM history");
    app.input(Input::R).unwrap();
    app.input(Input::QuickSave).unwrap();
    let file = app.saves.join("quick.json");
    let saved =
        blueglass_native::save::decode(&app.program, &std::fs::read(file).unwrap()).unwrap();
    let reading = saved.reading.unwrap();
    assert_eq!(reading.display_page, 1);
    assert_eq!(
        reading.cursor.unwrap().visible(),
        30,
        "screen two hasn't been revealed at save time"
    );
    app.input(Input::L).unwrap();
    app.input(Input::QuickLoad).unwrap();
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.read_page, 1);
    app.input(Input::Confirm).unwrap();
    assert_eq!(
        app.vm.state.pc, 1,
        "first confirm after load completes the current reveal"
    );
    app.input(Input::Confirm).unwrap();
    assert_eq!(
        app.read_page, 1,
        "the next paragraph continues below on screen two"
    );
    assert_eq!(app.vm.state.pc, 2);
    app.input(Input::Left).unwrap();
    assert_eq!(
        app.vm.state.pc, 1,
        "left still performs story rollback, not page browse"
    );
    assert_eq!(
        app.read_page, 1,
        "restored fully revealed history shows the end of its NVL buffer"
    );
    app.render().unwrap();
}
