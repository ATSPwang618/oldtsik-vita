#![cfg(feature = "test-input")]
use blueglass_native::{
    app::App,
    ir::{Choice, Expr, Instruction, Op, Program, Value},
    ui::{Input, Page},
    vm::{Event, Vm},
};
use std::path::PathBuf;

fn command(name: &str, args: &[&str]) -> Op {
    Op::Command {
        name: name.into(),
        args: args
            .iter()
            .map(|s| Expr::Literal {
                value: Value::Text((*s).into()),
            })
            .collect(),
        kwargs: Default::default(),
    }
}

fn solid(color: &str, transition: &str) -> Op {
    command("tsuki_solid", &[color, transition])
}

fn text(line: &str) -> Op {
    Op::Text { text: line.into() }
}

fn targets(app: &App, old: [u8; 3], new: [u8; 3], context: &str) {
    assert_eq!(
        app.media.test_transition_rgb(false, 480, 272).unwrap(),
        old,
        "{context}: outgoing"
    );
    assert_eq!(
        app.media.test_transition_rgb(true, 480, 272).unwrap(),
        new,
        "{context}: incoming"
    );
}

#[test]
fn deferred_mutations_use_the_last_interaction_as_the_transition_source() {
    std::env::set_var("SDL_VIDEODRIVER", "dummy");
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let root = std::env::var_os("BG_TEST_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let saves =
        std::env::temp_dir().join(format!("blueglass-stage-{}-{stamp}", std::process::id()));
    let mut app = App::new(root.join("local-data"), saves).unwrap();
    // This fixture isolates scene colors from the separate NVL regression.
    app.preferences.opacity = 0;
    app.program = Program {
        version: 1,
        source_id: "deferred-stage-test-v1".into(),
        labels: [("start".into(), 0)].into(),
        defaults: Default::default(),
        metadata: serde_json::Value::Null,
        ops: vec![
            solid("#ff0000", "nowaitdisp"),
            text("Red"),
            solid("#00ff00", "waitdisp"),
            command("tsuki_stop_sfx", &[]),
            solid("#0000ff", "waitdisp"),
            solid("#ffff00", "crossfade_fst"),
            text("Yellow"),
            solid("#00ff00", "waitdisp"),
            Op::Wait { seconds: None },
            solid("#ff00ff", "nowaitdisp"),
            solid("#0000ff", "waitdisp"),
            Op::Choice {
                items: vec![Choice {
                    caption: "OK".into(),
                    target: 12,
                    condition: None,
                }],
            },
            solid("#ffffff", "nowaitdisp"),
            text("White"),
            solid("#00ffff", "waitdisp"),
            command("tsuki_flash", &["#ffffff"]),
            text("Cyan after flash"),
            solid("#ff0000", "waitdisp"),
            command("hpunch", &[]),
            solid("#0000ff", "flash_black"),
            text("Blue after shake and flash"),
            solid("#00ff00", "nowaitdisp"),
            solid("#ffff00", "waitdisp"),
            command("tsuki_cinematic_pulse", &["red"]),
            solid("#ff00ff", "nowaitdisp"),
            text("Magenta"),
            Op::End,
        ]
        .into_iter()
        .enumerate()
        .map(|(i, op)| Instruction {
            file: "stage-fixture.rpy".into(),
            line: i + 1,
            op,
        })
        .collect(),
    };
    app.vm = Vm::new(&app.program, "start").unwrap();
    app.ui.reset(Page::Reading);
    app.advance().unwrap();
    app.advance().unwrap();
    targets(
        &app,
        [255, 0, 0],
        [255, 255, 0],
        "two deferred stage writes and intervening audio",
    );
    app.advance().unwrap();
    assert!(matches!(app.wait, Some(Event::Wait(None))));
    app.advance().unwrap();
    targets(
        &app,
        [0, 255, 0],
        [255, 0, 255],
        "manual pause publishes pending stage",
    );
    assert!(matches!(app.wait, Some(Event::Choice(_))));
    app.input(Input::Confirm).unwrap();
    targets(
        &app,
        [0, 0, 255],
        [255, 255, 255],
        "choice publishes pending stage",
    );
    app.reveal_text();
    app.input(Input::QuickSave).unwrap();
    app.advance().unwrap();
    targets(
        &app,
        [255, 255, 255],
        [0, 255, 255],
        "flash consumes pending stage",
    );
    app.advance().unwrap();
    targets(
        &app,
        [255, 0, 0],
        [0, 0, 255],
        "shake commits before a stage flash",
    );
    app.input(Input::Left).unwrap();
    app.advance().unwrap();
    targets(
        &app,
        [255, 0, 0],
        [0, 0, 255],
        "repeating a sequence after rollback",
    );
    app.input(Input::QuickLoad).unwrap();
    app.input(Input::Confirm).unwrap();
    app.advance().unwrap();
    targets(
        &app,
        [255, 255, 255],
        [0, 255, 255],
        "load reestablishes the old target",
    );
    app.advance().unwrap();
    app.preferences.motion = false;
    app.advance().unwrap();
    targets(
        &app,
        [255, 0, 0],
        [0, 0, 255],
        "motion disabled does not animate or recapture",
    );
    assert_eq!(app.vm.state.stage.name, "#ff00ff");
    app.render().unwrap();
    // Replacing the VM cannot carry this ending's presentation into a new run.
    app.vm = Vm::new(&app.program, "start").unwrap();
    app.preferences.motion = true;
    app.advance().unwrap();
    targets(
        &app,
        [0, 0, 0],
        [255, 0, 0],
        "fresh VM starts with a black stage",
    );
    app.shutdown().unwrap();
}
