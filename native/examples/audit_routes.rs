//! Bounded headless route traversal. Semantic execution coverage, not visual/audio equivalence.
use blueglass_native::{
    ir::{Program, Value},
    save,
    vm::{Event, Vm},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
fn main() -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let p = Program::load(&root.join("local-data/story.json"))?;
    let nodes = p.metadata["FLOWCHART_NODES"]
        .as_array()
        .ok_or("No chart nodes")?;
    let mut scenarios = Vec::new();
    let (mut seen_text, mut seen_label, mut choice_sites) =
        (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    let mut worst_events = 0;
    let mut failures = Vec::new();
    for master in [false, true] {
        for seed in 0..6u64 {
            for node in nodes {
                let label = node["branch_label"].as_str().ok_or("No chart target")?;
                let mut vm = Vm::new(&p, label)?;
                vm.global
                    .vars
                    .insert("persistent.unlock_all_routes".into(), Value::Bool(master));
                if let Some(preset) = node["preset"].as_object() {
                    for (k, v) in preset {
                        vm.state.vars.insert(
                            k.clone(),
                            serde_json::from_value(v.clone()).map_err(|e| e.to_string())?,
                        );
                    }
                }
                let (mut events, mut choices, mut texts, mut ended) = (0, 0, 0, false);
                let mut rng = seed + 1;
                let mut visits = BTreeMap::new();
                while events < 100_000 {
                    events += 1;
                    match vm.run(&p) {
                        Ok(Event::Text(_)) => {
                            texts += 1;
                            seen_text.extend(vm.global.read.iter().copied());
                        }
                        Ok(Event::Choice(options)) => {
                            choices += 1;
                            let id = vm.state.pending_choice.unwrap();
                            choice_sites.insert(id);
                            let n = visits.entry(id).or_insert(0usize);
                            *n += 1;
                            if *n > 100 {
                                failures.push(format!(
                                    "loop at choice {id} in {label}, master={master}, seed={seed}"
                                ));
                                break;
                            }
                            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
                            let selected = if seed == 0 {
                                0
                            } else if seed == 1 {
                                options.len() - 1
                            } else {
                                (rng >> 32) as usize % options.len()
                            };
                            vm.choose(&p, selected)?;
                        }
                        Ok(Event::End) => {
                            ended = true;
                            break;
                        }
                        Ok(_) => {}
                        Err(e) => {
                            failures.push(format!("{label}, master={master}, seed={seed}: {e}"));
                            break;
                        }
                    }
                    if texts == 150 {
                        let bytes =
                            save::encode_with_history(&p, &vm.state, &vm.history, "route-check")?;
                        let decoded = save::decode(&p, &bytes)?;
                        if decoded.state != vm.state {
                            return Err("Save state differs".into());
                        }
                    }
                }
                if events >= 100_000 {
                    failures.push(format!("event limit {label}, master={master}, seed={seed}"));
                }
                seen_label.extend(vm.global.seen_labels.iter().cloned());
                worst_events = worst_events.max(events);
                scenarios.push(serde_json::json!({"id":node["id"],"label":label,"master_unlock":master,"seed":seed,"events":events,"texts":texts,"choices":choices,"ended":ended}));
            }
        }
    }
    let report = serde_json::json!({"scope":"Bounded native VM only; chart presets are injected like the reference dispatcher. No claim of full branch, rendering, audio, save migration or hardware equivalence.","source_id":p.source_id,"scenarios":scenarios,"unique_text_instructions":seen_text.len(),"unique_labels":seen_label.len(),"unique_choice_sites":choice_sites.len(),"worst_event_count":worst_events,"failures":failures});
    std::fs::write(
        root.join("validation/route-traversal.json"),
        serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    println!(
        "{} scenarios, {} unique texts, {} labels, {} choice sites, {} failures",
        report["scenarios"].as_array().unwrap().len(),
        seen_text.len(),
        seen_label.len(),
        choice_sites.len(),
        report["failures"].as_array().unwrap().len()
    );
    if !report["failures"].as_array().unwrap().is_empty() {
        return Err(report["failures"].to_string());
    }
    Ok(())
}
