//! Emit deterministic chart policy scenarios for an actually executed isolated Ren'Py oracle.
use blueglass_native::{
    chart::Chart,
    ir::{Program, Value},
    vm::Vm,
};
use serde_json::json;
fn main() -> Result<(), String> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let p = Program::load(&root.join("local-data/story.json"))?;
    let c = Chart::from_metadata(&p.metadata)?;
    let mut cases = vec![
        json!({"id":"fresh","seen":[],"flags":{},"master":false}),
        json!({"id":"master","seen":[],"flags":{},"master":true}),
    ];
    for n in &c.nodes {
        for field in ["seen", "branch"] {
            let label = if field == "seen" {
                &n.seen_label
            } else {
                &n.branch_label
            };
            cases.push(
                json!({"id":format!("{}-{field}",n.id),"seen":[label],"flags":{},"master":false}),
            );
        }
    }
    let endings = [
        ("clear_ark_true", "s52a"),
        ("clear_ark_good", "s53a"),
        ("clear_ciel_true", "s310"),
        ("clear_ciel_good", "s308"),
        ("clear_akiha_true", "s385"),
        ("clear_akiha_good", "s384"),
        ("clear_hisui_true", "s412"),
        ("clear_hisui_good", "s413"),
        ("clear_kohaku_true", "s429"),
    ];
    for (i, (key, label)) in endings.iter().enumerate() {
        cases.push(
            json!({"id":format!("ending-flag-{i}"),"seen":[],"flags":{*key:1},"master":false}),
        );
        cases.push(
            json!({"id":format!("ending-label-{i}"),"seen":[label],"flags":{},"master":false}),
        );
    }
    let flags = endings
        .iter()
        .map(|(key, _)| ((*key).into(), json!(1)))
        .collect::<serde_json::Map<_, _>>();
    cases.push(json!({"id":"nine-flags","seen":[],"flags":flags,"master":false}));
    cases.push(json!({"id":"nine-labels","seen":endings.iter().map(|(_,l)|*l).collect::<Vec<_>>(),"flags":{},"master":false}));
    let mut rows = Vec::new();
    for case in &cases {
        let mut vm = Vm::new(&p, "start")?;
        vm.global.vars.insert(
            "persistent.unlock_all_routes".into(),
            Value::Bool(case["master"].as_bool().unwrap()),
        );
        for v in case["seen"].as_array().unwrap() {
            vm.global.seen_labels.insert(v.as_str().unwrap().into());
        }
        for (key, value) in case["flags"].as_object().unwrap() {
            vm.global.vars.insert(
                format!("persistent.{key}"),
                Value::Number(value.as_i64().unwrap() as f64),
            );
        }
        rows.push(json!({"id":case["id"],"unlocked":(0..c.nodes.len()).map(|i|c.unlocked(i,&p,&vm)).collect::<Vec<_>>(),"cleared_count":vm.cleared_count()}));
    }
    let mut missing = p.clone();
    missing.labels.remove(&c.nodes[1].seen_label);
    let mut vm = Vm::new(&p, "start")?;
    vm.global
        .vars
        .insert("persistent.unlock_all_routes".into(), Value::Bool(true));
    let output = json!({"source_id":p.source_id,"cases":rows,"unavailable_with_master":c.unlocked(1,&missing,&vm)});
    std::fs::write(
        root.join("validation/chart-policy-cases.json"),
        serde_json::to_vec_pretty(&cases).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(
        root.join("validation/chart-policy-native.json"),
        serde_json::to_vec_pretty(&output).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    println!("Exported {} chart policy cases", cases.len());
    Ok(())
}
