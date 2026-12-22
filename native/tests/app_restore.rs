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
fn save_and_load(app: &mut App) {
    app.input(Input::Start).unwrap();
    app.ui.open(Page::Save);
    app.input(Input::Confirm).unwrap();
    if app.ui.page == Page::Confirm {
        app.input(Input::Confirm).unwrap();
    }
    app.ui.reset(Page::Load);
    app.input(Input::Confirm).unwrap();
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.ui.page, Page::Reading);
}
#[test]
fn app_restores_choices_history_cursor_and_script_waits() {
    std::env::set_var("SDL_VIDEODRIVER", "dummy");
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let root = std::env::var_os("BG_TEST_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    let saves = support::fresh_saves("restore");
    let mut app = App::new(root.join("local-data"), saves).unwrap();
    app.preferences.motion = false;
    app.program = program(vec![
        Op::Text { text: "A".into() },
        Op::Choice {
            items: vec![Choice {
                caption: "yes".into(),
                target: 2,
                condition: None,
            }],
        },
        Op::Text {
            text: "BCDE".into(),
        },
        Op::Wait { seconds: None },
        Op::Text {
            text: "after wait".into(),
        },
        Op::End,
    ]);
    app.vm = Vm::new(&app.program, "start").unwrap();
    app.ui.reset(Page::Reading);
    app.advance().unwrap();
    app.advance().unwrap();
    app.input(Input::Confirm).unwrap();
    app.input(Input::Left).unwrap();
    assert_eq!(
        app.choices,
        vec!["yes"],
        "rollback must restore active choice UI, not stale dialogue"
    );
    assert!(app.vm.state.pending_choice.is_some());
    app.input(Input::Confirm).unwrap();
    app.reveal_text();
    // The last paragraph and its choice snapshot share one history row.
    app.input(Input::History).unwrap();
    assert_eq!(app.ui.page, Page::History);
    app.input(Input::Confirm).unwrap();
    assert_eq!(
        app.choices,
        vec!["yes"],
        "history choice must restore choice controls"
    );
    app.input(Input::Confirm).unwrap();
    // Cursor starts unrevealed; saving/loading must not silently reveal it.
    save_and_load(&mut app);
    let pc = app.vm.state.pc;
    app.input(Input::Confirm).unwrap();
    assert_eq!(
        app.vm.state.pc, pc,
        "first confirmation after loading should reveal current text, not skip it"
    );
    app.input(Input::Confirm).unwrap();
    assert!(matches!(
        app.wait,
        Some(blueglass_native::vm::Event::Wait(None))
    ));
    save_and_load(&mut app);
    let pc = app.vm.state.pc;
    app.update().unwrap();
    assert_eq!(app.vm.state.pc, pc, "indefinite wait must survive load");
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.vm.state.page.last().unwrap(), "after wait");
    // A timed script pause must freeze while its menu is open.
    app.program = program(vec![
        Op::Wait {
            seconds: Some(Expr::Literal {
                value: Value::Number(0.08),
            }),
        },
        Op::Text {
            text: "after timer".into(),
        },
        Op::End,
    ]);
    app.vm = Vm::new(&app.program, "start").unwrap();
    app.ui.reset(Page::Reading);
    app.advance().unwrap();
    app.update().unwrap();
    app.input(Input::Start).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(100));
    app.update().unwrap();
    app.input(Input::Start).unwrap();
    app.update().unwrap();
    assert!(
        matches!(app.wait, Some(blueglass_native::vm::Event::Wait(Some(_)))),
        "menu time must not consume script pause"
    );
    // Left at the first readable page is a normal boundary, not a fatal error.
    app.program = program(vec![
        Op::Text {
            text: "first".into(),
        },
        Op::End,
    ]);
    app.vm = Vm::new(&app.program, "start").unwrap();
    app.ui.reset(Page::Reading);
    app.advance().unwrap();
    assert!(
        app.input(Input::Left).is_ok(),
        "no previous history must not terminate the runtime"
    );
    // Quick slots are dedicated native slots, never overwrite numbered saves.
    app.reveal_text();
    app.input(Input::QuickSave).unwrap();
    assert!(app.saves.join("quick.json").is_file());
    assert!(app.saves.join("slot-001.json").is_file());
    app.input(Input::QuickLoad).unwrap();
    assert_eq!(app.ui.page, Page::Confirm);
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.vm.state.page.last().unwrap(), "first");
    let numbered_before = std::fs::read(app.saves.join("slot-001.json")).unwrap();
    app.input(Input::Start).unwrap();
    app.input(Input::Up).unwrap();
    assert_eq!(app.ui.focus_zone, blueglass_native::ui::FocusZone::Back);
    app.input(Input::Down).unwrap();
    app.input(Input::Down).unwrap();
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.ui.page, Page::Save);
    app.input(Input::Down).unwrap();
    app.input(Input::Down).unwrap();
    assert_eq!(app.ui.focus, blueglass_native::ui::QUICK_SLOT_FOCUS);
    app.input(Input::Confirm).unwrap();
    assert_eq!(
        app.ui.page,
        Page::Save,
        "quick slot must also settle before confirming"
    );
    app.media.delay(150);
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.ui.page, Page::Confirm, "quick overwrite is explicit");
    app.input(Input::Confirm).unwrap();
    assert_eq!(
        std::fs::read(app.saves.join("slot-001.json")).unwrap(),
        numbered_before
    );
    app.input(Input::Back).unwrap();
    app.input(Input::Down).unwrap();
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.ui.page, Page::Load);
    #[cfg(feature = "test-input")]
    {
        let quick = blueglass_native::ui::quick_slot_rect();
        app.media
            .inject_tap(quick.x + quick.w / 2, quick.y + quick.h / 2);
        for _ in 0..32 {
            app.poll().unwrap();
            if app.ui.page == Page::Confirm {
                break;
            }
        }
    }
    #[cfg(not(feature = "test-input"))]
    {
        app.input(Input::Down).unwrap();
        app.input(Input::Down).unwrap();
        app.media.delay(150);
        app.input(Input::Confirm).unwrap();
    }
    assert_eq!(app.ui.page, Page::Confirm);
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.vm.state.page.last().unwrap(), "first");
    // Saving from a menu during a timed wait preserves its remaining duration.
    app.program = program(vec![
        Op::Wait {
            seconds: Some(Expr::Literal {
                value: Value::Number(0.2),
            }),
        },
        Op::Text {
            text: "timer finished".into(),
        },
        Op::End,
    ]);
    app.vm = Vm::new(&app.program, "start").unwrap();
    app.ui.reset(Page::Reading);
    app.advance().unwrap();
    app.input(Input::Start).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(240));
    app.ui.open(Page::Save);
    app.input(Input::Confirm).unwrap();
    if app.ui.page == Page::Confirm {
        app.input(Input::Confirm).unwrap();
    }
    let bytes = std::fs::read(app.saves.join("slot-001.json")).unwrap();
    let decoded = blueglass_native::save::decode(&app.program, &bytes).unwrap();
    assert!(
        decoded.reading.unwrap().remaining_ms > 100,
        "saving from paused menu must not consume the timer"
    );
    // New non-text interactions must not retain a cursor for a page that was cleared.
    app.program = program(vec![
        Op::Text { text: "old".into() },
        Op::ClearPage,
        Op::Wait { seconds: None },
        Op::End,
    ]);
    app.vm = Vm::new(&app.program, "start").unwrap();
    app.ui.reset(Page::Reading);
    app.advance().unwrap();
    app.reveal_text();
    app.input(Input::Confirm).unwrap();
    save_and_load(&mut app);
    assert!(matches!(
        app.wait,
        Some(blueglass_native::vm::Event::Wait(None))
    ));
    app.shutdown().unwrap();
}
