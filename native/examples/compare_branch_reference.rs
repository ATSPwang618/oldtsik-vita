//! Compare a real isolated Ren'Py branch with the native VM, not a synthetic oracle.
use blueglass_native::{
    ir::Program,
    vm::{Event, Vm},
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

fn read_json(path: &Path) -> Result<Value, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display()))
}

fn main() -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut args = std::env::args_os().skip(1);
    let trace_path = PathBuf::from(
        args.next()
            .ok_or("Usage: compare_branch_reference TRACE_JSON [REPORT_JSON]")?,
    );
    let report_path = args
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("validation/branch-reference-comparison.json"));
    if args.next().is_some() {
        return Err("Unexpected extra arguments".into());
    }
    let reference = read_json(&trace_path)?;
    if reference["version"] != 1 || reference["save_persistent"] != false {
        return Err("Unknown trace version or reference persistent writes enabled".into());
    }
    let texts = reference["texts"].as_array().ok_or("Missing text trace")?;
    let choices = reference["choices"]
        .as_array()
        .ok_or("Missing reference choices")?;
    let selections = reference["choice_indices"]
        .as_array()
        .ok_or("Missing selection trace")?;
    if texts.len() <= 187 || choices.len() != selections.len() + 1 {
        return Err(
            "Trace must extend beyond the original 187-text sample and stop at the next choice"
                .into(),
        );
    }
    let source = root
        .parent()
        .ok_or("Missing workspace")?
        .join("old-game/BlueGlassHD-2.2.1-win/game");
    let mut source_files = 0;
    for (relative, expected) in reference["reference_source_sha256"]
        .as_object()
        .ok_or("Missing provenance")?
    {
        if !relative.ends_with(".rpy")
            || relative.contains("..")
            || Path::new(relative).is_absolute()
        {
            return Err(format!("Unsafe provenance path {relative}"));
        }
        let actual = format!(
            "{:x}",
            Sha256::digest(std::fs::read(source.join(relative)).map_err(|e| e.to_string())?)
        );
        if Some(actual.as_str()) != expected.as_str() {
            return Err(format!("Reference source changed: {relative}"));
        }
        source_files += 1;
    }
    if source_files < 39 {
        return Err("Insufficient reference source provenance".into());
    }
    let variables = texts[0]["vars"]
        .as_object()
        .ok_or("Missing reference variables")?;
    let program = Program::load(&root.join("local-data/story.json"))?;
    let start = reference["start_label"]
        .as_str()
        .ok_or("Missing start label")?;
    let mut vm = Vm::new(&program, start)?;
    let mut actual = Vec::new();
    let mut actual_choices = Vec::new();
    let mut reached_following_choice = false;
    for _ in 0..50000 {
        match vm.run(&program)? {
            Event::Text(text) => {
                let vars = variables
                    .keys()
                    .map(|key| (key.clone(), json!(vm.number(key) as i64)))
                    .collect::<serde_json::Map<_, _>>();
                actual.push(json!({"text":text,"stage":{"kind":vm.state.stage.kind,"name":vm.state.stage.name,
                    "slots":vm.state.stage.slots,"monochrome":vm.state.stage.monochrome},"vars":vars}));
            }
            Event::Choice(captions) => {
                let choice_number = actual_choices.len();
                actual_choices.push(json!(captions));
                if choice_number == selections.len() {
                    reached_following_choice = true;
                    break;
                }
                let index = selections[choice_number]
                    .as_u64()
                    .ok_or("Invalid selected index")? as usize;
                vm.choose(&program, index)?;
            }
            Event::End => break,
            _ => (),
        }
    }
    let mut differences = Vec::new();
    if actual.len() != texts.len() {
        differences.push(format!(
            "Text count: native {} vs reference {}",
            actual.len(),
            texts.len()
        ));
    }
    for (index, (a, b)) in actual.iter().zip(texts).enumerate() {
        if a != b {
            differences.push(format!("Text event {index}: native={a} reference={b}"));
            break;
        }
    }
    if actual_choices != *choices {
        differences.push("Choice captions/order differ".into());
    }
    if !reached_following_choice {
        differences.push("Did not reach following choice within budget".into());
    }
    let report = json!({
        "source_id":program.source_id,"trace":trace_path,"trace_sha256":format!("{:x}",Sha256::digest(std::fs::read(&trace_path).map_err(|e|e.to_string())?)),
        "reference_runtime":reference["runtime"],"start_label":start,"selected_indices":selections,
        "reference_text_events":texts.len(),"native_text_events":actual.len(),"choice_boundaries":actual_choices.len(),
        "local_variables_per_text":variables.len(),"source_files_hash_checked":source_files,
        "reached_following_choice":reached_following_choice,"differences":differences,
        "save_isolation":{"basedir":reference["basedir"],"gamedir":reference["gamedir"],"savedir":reference["savedir"],
            "extra_savedirs":reference["extra_savedirs"],"save_persistent":reference["save_persistent"]},
        "scope":"One real original choice and following text/state/choice sequence. Not audio, timing, pixels, full-route, whole-game or Vita validation."
    });
    std::fs::write(
        &report_path,
        serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    println!("{} text events, {} choices, {} local variables, {} source hashes; {} differences. Report: {}",
        actual.len(),actual_choices.len(),variables.len(),source_files,differences.len(),report_path.display());
    if !differences.is_empty() {
        return Err(differences.join("\n"));
    }
    Ok(())
}
