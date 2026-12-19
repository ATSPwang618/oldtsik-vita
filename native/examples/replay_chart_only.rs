//! Cover chart-only prose using an earned campaign copy; never opens player-data.
#[cfg(feature = "media")]
fn main() -> Result<(), String> {
    use blueglass_native::{
        app::App,
        ir::Value,
        ui::{Input, Page},
        vm::{Event, Vm},
    };
    use std::{collections::BTreeSet, fs, path::PathBuf};
    let root = std::env::var_os("BG_TEST_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    let out = root.join("validation/full-routes");
    let report: serde_json::Value = serde_json::from_slice(
        &fs::read(out.join("windows-nine-endings-first-report.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    if report["complete"] != true {
        return Err("earned campaign incomplete".into());
    }
    let source = PathBuf::from(
        report["isolated_saves"]
            .as_str()
            .ok_or("isolated save path missing")?,
    )
    .canonicalize()
    .map_err(|e| e.to_string())?;
    let trusted = out.canonicalize().map_err(|e| e.to_string())?;
    if !source.starts_with(&trusted) {
        return Err("refuse save path outside validation workspace".into());
    }
    let id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis();
    let saves = out.join(format!("chart-only-{id}-saves"));
    fs::create_dir(&saves).map_err(|e| e.to_string())?;
    for file in fs::read_dir(&source).map_err(|e| e.to_string())? {
        let file = file.map_err(|e| e.to_string())?;
        if file.file_type().map_err(|e| e.to_string())?.is_file() {
            fs::copy(file.path(), saves.join(file.file_name())).map_err(|e| e.to_string())?;
        }
    }
    let data = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or(root.join("local-data"));
    let mut app = App::new(data, saves.clone())?;
    app.preferences.motion = false;
    app.preferences.cps = 0;
    app.preferences.aspect = 2;
    if app.vm.get("persistent.unlock_all_routes").truth() || app.vm.cleared_count() != 9 {
        return Err("requires nine naturally earned endings without master unlock".into());
    }
    let mut outcomes = vec![];
    // s53's prelude is an original chart-exclusive entry, unlike the normal GOOD branch.
    for node_id in ["arc_10"] {
        app.ui.reset(Page::Chart);
        if !app.chart_select(node_id) {
            return Err("chart node missing".into());
        }
        let index = app.chart_selected().ok_or("chart selection missing")?;
        if !app.chart.unlocked(index, &app.program, &app.vm) {
            return Err("chart node not naturally unlocked".into());
        }
        let node = app.chart.nodes[index].clone();
        let mut witness = Vm::new(&app.program, &node.branch_label)?;
        witness.global = app.vm.global.clone();
        witness.rollback_limit = 0;
        for (k, v) in &node.preset {
            witness.state.vars.insert(k.clone(), v.clone());
        }
        let mut choices = vec![];
        loop {
            match witness.run(&app.program)? {
                Event::Choice(_) => {
                    choices.push((witness.state.pending_choice.unwrap(), 0));
                    witness.choose(&app.program, 0)?;
                }
                Event::End => break,
                _ => {}
            }
        }
        app.input(Input::Confirm)?;
        app.ui.focus = 0;
        app.input(Input::Confirm)?;
        if app.ui.page != Page::Confirm {
            return Err("chart jump confirmation missing".into());
        }
        app.ui.focus = 0;
        app.input(Input::Confirm)?;
        if app.ui.page != Page::Reading {
            return Err("chart did not enter story".into());
        }
        let (mut at, mut inputs) = (0, 0);
        let mut visited = BTreeSet::new();
        while app.ui.page == Page::Reading {
            inputs += 1;
            if inputs > 20000 {
                return Err("chart replay input budget".into());
            }
            if matches!(app.wait, Some(Event::Text(_))) {
                visited.insert(app.vm.state.pc - 1);
            }
            app.reveal_text();
            if inputs % 100 == 0 {
                app.render()?;
                app.media.present();
            }
            if let Some(pc) = app.vm.state.pending_choice {
                let (expected, selected) = choices.get(at).ok_or("extra chart choice")?;
                if pc != *expected {
                    return Err("chart choice mismatch".into());
                }
                app.ui.focus = *selected;
                at += 1;
            }
            app.input(Input::Confirm)?;
        }
        if at != choices.len() || !app.vm.state.ended || app.ui.page != Page::Title {
            return Err("chart route not completed".into());
        }
        let s53 = app.program.labels["s53"];
        let s53a = app.program.labels["s53a"];
        let prelude: BTreeSet<_> = (s53..s53a)
            .filter(|&pc| {
                matches!(
                    app.program.ops[pc].op,
                    blueglass_native::ir::Op::Text { .. }
                )
            })
            .collect();
        if !visited.is_superset(&prelude) {
            return Err("chart-only prelude text missing".into());
        }
        outcomes.push(serde_json::json!({"node":node_id,"entry":node.branch_label,"preset_source":"actual chart UI applies original metadata preset","inputs":inputs,"text_pcs":visited,"chart_only_prelude_texts":prelude.len(),"choices":at,"completed":true}));
    }
    if app.vm.get("persistent.unlock_all_routes") != Value::Bool(false) {
        return Err("master unlock changed".into());
    }
    let result = serde_json::json!({"scope":"Real Windows App chart selection/jump/confirmation from copied earned nine-ending validation saves; fast-confirmed reading, motion off; no player saves touched","isolated_saves":saves,"outcomes":outcomes,"complete":true});
    fs::write(
        out.join("windows-chart-only-report.json"),
        serde_json::to_vec_pretty(&result).unwrap(),
    )
    .map_err(|e| e.to_string())?;
    app.shutdown()?;
    println!("Chart-only prelude completed through real chart UI.");
    Ok(())
}
#[cfg(not(feature = "media"))]
fn main() -> Result<(), String> {
    Err("build with --features media".into())
}
