//! Native SDL timed-frame evidence; isolated data only, not a device benchmark.
#[cfg(feature = "test-input")]
fn main() -> Result<(), String> {
    use blueglass_native::{
        app::App,
        ir::{Instruction, Op, Program},
        ui::{Input, Page},
        vm::Vm,
    };
    use std::{collections::BTreeMap, path::PathBuf};
    let args: Vec<_> = std::env::args_os().collect();
    if args.len() != 4 {
        return Err("preview_classic_motion DATA NEW-SAVES OUTPUT".into());
    }
    let saves = PathBuf::from(&args[2]);
    std::fs::create_dir(&saves).map_err(|e| e.to_string())?;
    let out = PathBuf::from(&args[3]);
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let mut app = App::new(PathBuf::from(&args[1]), saves)?;
    app.preferences.aspect = 2;
    app.preferences.motion = true;
    let shot = |app: &App, name: &str, time: u32| -> Result<(), String> {
        app.render_at(time)?;
        app.media
            .screenshot(&out.join(format!("{name}.png")).to_string_lossy())
    };
    shot(&app, "title-original", 100)?;
    app.input(Input::Right)?;
    for (i, dt) in [0, 35, 70, 105, 140].into_iter().enumerate() {
        shot(&app, &format!("title-focus-{i}"), 200 + dt)?;
    }
    app.ui.open(Page::Settings);
    shot(&app, "settings-enter-start", 500)?;
    shot(&app, "settings-enter-end", 740)?;
    app.input(Input::R)?;
    for (i, dt) in [0, 40, 80, 160].into_iter().enumerate() {
        shot(&app, &format!("settings-tab-{i}"), 800 + dt)?;
    }
    // The real rendering/input stack is exercised with a small labelled test script.
    // This is presentation evidence, not a full-route playthrough.
    let rows = vec![
        Op::Text {
            text: "　夕阳一点一点，染红了空无一人的教室。".into(),
        },
        Op::Text {
            text: "　风从窗边经过，翻动了桌上的书页。".into(),
        },
        Op::Wait { seconds: None },
        Op::ClearPage,
        Op::Text {
            text: "　那一天，我再次望见了那轮月亮。".into(),
        },
        Op::End,
    ];
    app.program = Program {
        version: 1,
        source_id: "native-classic-presentation".into(),
        labels: BTreeMap::from([("start".into(), 0)]),
        defaults: BTreeMap::new(),
        metadata: serde_json::Value::Null,
        ops: rows
            .into_iter()
            .map(|op| Instruction {
                file: "isolated-motion-fixture".into(),
                line: 1,
                op,
            })
            .collect(),
    };
    app.vm = Vm::new(&app.program, "start")?;
    app.vm.state.stage.kind = "bg".into();
    app.vm.state.stage.name = "bg_06b".into();
    app.ui.reset(Page::Reading);
    app.advance()?;
    app.reveal_text();
    shot(&app, "reading-one", 1200)?;
    shot(&app, "reading-one-settled", 1500)?;
    app.advance()?;
    app.reveal_text();
    for (i, dt) in [0, 45, 90, 135, 180].into_iter().enumerate() {
        shot(&app, &format!("reading-append-{i}"), 1600 + dt)?;
    }
    app.input(Input::Confirm)?;
    shot(&app, "reading-wait-unchanged", 1800)?;
    app.input(Input::Confirm)?;
    app.reveal_text();
    for (i, dt) in [0, 55, 110, 165, 220].into_iter().enumerate() {
        shot(&app, &format!("reading-clear-{i}"), 1900 + dt)?;
    }
    app.preferences.motion = false;
    shot(&app, "reading-motion-off", 2200)?;
    app.shutdown()?;
    println!("Native classic-motion frames captured; fixture and saves isolated. Not Vita/device or timing performance evidence.");
    Ok(())
}
#[cfg(not(feature = "test-input"))]
fn main() -> Result<(), String> {
    Err("--features test-input required".into())
}
