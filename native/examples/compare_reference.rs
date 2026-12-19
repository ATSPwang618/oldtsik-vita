//! Independent runtime semantic comparison with an isolated, actually executed RenPy trace.
use blueglass_native::{
    ir::Program,
    vm::{Event, Vm},
};
fn main() -> Result<(), String> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let p = Program::load(&root.join("local-data/story.json"))?;
    let reference: Vec<serde_json::Value> = serde_json::from_slice(
        &std::fs::read(root.join("validation/reference-trace.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    if reference.is_empty() {
        return Err("Reference instrumentation did not capture text".into());
    }
    let mut vm = Vm::new(&p, "f21")?;
    let mut actual = Vec::new();
    let mut reached_choice = false;
    for _ in 0..10000 {
        match vm.run(&p)? {
            Event::Text(text) => {
                let vars = reference[0]["vars"]
                    .as_object()
                    .ok_or("Reference vars")?
                    .keys()
                    .map(|k| (k.clone(), serde_json::json!(vm.number(k) as i64)))
                    .collect::<serde_json::Map<_, _>>();
                actual.push(serde_json::json!({"text":text,"stage":{"kind":vm.state.stage.kind,"name":vm.state.stage.name,"slots":vm.state.stage.slots,"monochrome":vm.state.stage.monochrome},"vars":vars}));
            }
            Event::Choice(_) => {
                reached_choice = true;
                break;
            }
            Event::End => break,
            _ => {}
        }
    }
    let mut differences = Vec::new();
    if actual.len() != reference.len() {
        differences.push(format!(
            "Length {} native vs {} reference",
            actual.len(),
            reference.len()
        ));
    }
    for (i, (a, b)) in actual.iter().zip(reference.iter()).enumerate() {
        if a != b {
            differences.push(format!("Text event {i}: native={} reference={}", a, b));
            break;
        }
    }
    let report = serde_json::json!({"reference":"isolated actual RenPy f21->first choice", "source_id":p.source_id,"reference_text_events":reference.len(),"native_text_events":actual.len(),"reached_choice":reached_choice,"differences":differences,"local_variables_per_text":reference[0]["vars"].as_object().map(|v|v.len()),"scope":"Compare dialogue order/content, stage kind/name/slots/monochrome and enumerated local route variables at text boundaries only. Not pixel/audio timing, page layout, whole game or Vita equivalence."});
    std::fs::write(
        root.join("validation/reference-comparison.json"),
        serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    println!("{report}");
    if !reached_choice || !differences.is_empty() {
        return Err("Semantic comparison differs".into());
    }
    Ok(())
}
