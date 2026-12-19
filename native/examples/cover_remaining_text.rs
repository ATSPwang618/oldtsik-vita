//! Fill remaining App text coverage with complete real-VM choice witnesses.
use blueglass_native::{
    ir::{Program, Value},
    save, story_overlay,
    vm::{Event, Global, Vm},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::PathBuf,
};
#[derive(Clone, Serialize, Deserialize)]
struct Pick {
    pc: usize,
    visible: usize,
    original: usize,
    label: String,
    caption: String,
}
#[derive(Deserialize)]
struct Trace {
    parent: Option<usize>,
    pick: Option<Pick>,
}
#[derive(Deserialize)]
struct Prefixes {
    source_id: String,
    text_traces: BTreeMap<usize, usize>,
    arena: Vec<Trace>,
}
fn main() -> Result<(), String> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let out = root.join("validation/full-routes");
    let mut p = Program::load(&root.join("local-data/story.json"))?;
    story_overlay::apply_local(&mut p, &root.join("local-data"))?;
    let prefixes: Prefixes = serde_json::from_slice(
        &fs::read(out.join("final-prefixes.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    if prefixes.source_id != p.source_id {
        return Err("prefix identity mismatch".into());
    }
    let read = |name: &str| -> Result<serde_json::Value, String> {
        serde_json::from_slice(&fs::read(out.join(name)).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())
    };
    let windows = read("windows-all-terminals-app-report.json")?;
    let linux = read("linux-app-report.json")?;
    if windows["complete"] != true || linux["complete"] != true {
        return Err("full campaigns still running".into());
    }
    let linux_saves = PathBuf::from(
        linux["isolated_saves"]
            .as_str()
            .ok_or("Linux audit saves missing")?,
    )
    .canonicalize()
    .map_err(|e| e.to_string())?;
    if !linux_saves.starts_with(out.canonicalize().map_err(|e| e.to_string())?) {
        return Err("save path outside audit directory".into());
    }
    let global: Global = save::decode_document(
        &p.source_id,
        &fs::read(linux_saves.join("global.json")).map_err(|e| e.to_string())?,
    )?;
    for e in blueglass_native::affection::ENDINGS {
        if !global
            .vars
            .get(&format!("persistent.{}", e.flag))
            .unwrap_or(&Value::Null)
            .truth()
        {
            return Err("unearned ending".into());
        }
    }
    if global
        .vars
        .get("persistent.unlock_all_routes")
        .unwrap_or(&Value::Null)
        .truth()
    {
        return Err("master unlock not allowed".into());
    }
    let covered: BTreeSet<usize> =
        serde_json::from_value(windows["read_text_pcs"].clone()).map_err(|e| e.to_string())?;
    let expected: BTreeSet<_> = prefixes.text_traces.keys().copied().collect();
    let mut missing: BTreeSet<_> = expected.difference(&covered).copied().collect();
    let before = missing.len();
    let mut routes = vec![];
    while let Some(&target) = missing.first() {
        let mut at = Some(prefixes.text_traces[&target]);
        let mut path = vec![];
        while let Some(id) = at {
            if let Some(pick) = &prefixes.arena[id].pick {
                path.push(pick.clone());
            }
            at = prefixes.arena[id].parent;
        }
        path.reverse();
        let mut vm = Vm::new(&p, "start")?;
        vm.global = global.clone();
        vm.global.read.clear();
        vm.rollback_limit = 0;
        let (mut chosen, mut step, mut events) = (vec![], 0, 0);
        loop {
            events += 1;
            if events > 150000 {
                return Err("coverage replay event budget".into());
            }
            match vm.run(&p)? {
                Event::Choice(_) => {
                    let pc = vm.state.pending_choice.unwrap();
                    let options = vm.choices(&p)?;
                    let visible = if let Some(pick) = path.get(step) {
                        if pick.pc != pc {
                            return Err(format!(
                                "coverage prefix PC mismatch: expected {}, got {pc}",
                                pick.pc
                            ));
                        }
                        pick.visible
                    } else {
                        0
                    };
                    let (original, caption) = options
                        .get(visible)
                        .ok_or("coverage visible choice missing")?
                        .clone();
                    chosen.push(Pick {
                        pc,
                        visible,
                        original,
                        label: vm.state.label.clone(),
                        caption,
                    });
                    vm.choose(&p, visible)?;
                    step += 1;
                }
                Event::Text(t) => {
                    blueglass_native::text::parse(&t)?;
                }
                Event::End => break,
                _ => {}
            }
        }
        if !vm.global.read.contains(&target) {
            return Err(format!("coverage prefix missed {target}"));
        }
        let gained = missing.intersection(&vm.global.read).count();
        missing.retain(|pc| !vm.global.read.contains(pc));
        routes.push(serde_json::json!({"ending":format!("coverage-{target}"),"entry":"start","choices":chosen,"gained_texts":gained}));
        eprintln!(
            "Coverage witness {} gained {gained} texts; {} remaining",
            routes.len(),
            missing.len()
        );
        if routes.len() > 500 {
            return Err("coverage witness count budget".into());
        }
    }
    let result = serde_json::json!({"source_id":p.source_id,"campaign":[],"supplemental":routes,"resume_from":windows["isolated_saves"],"scope":"Complete new-game choice paths for residual App coverage, continuing only copied naturally earned validation global state","missing_before":before,"expected_normal_texts":expected.len()});
    fs::write(
        out.join("coverage-plan.json"),
        serde_json::to_vec_pretty(&result).unwrap(),
    )
    .map_err(|e| e.to_string())?;
    println!(
        "Coverage plan: {} paths for {before} text PCs",
        result["supplemental"].as_array().unwrap().len()
    );
    Ok(())
}
