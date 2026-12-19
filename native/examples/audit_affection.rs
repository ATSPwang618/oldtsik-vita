//! Native heroine metadata and synthetic states for a separately executed original Ren'Py oracle.
use blueglass_native::{
    affection::{self, ENDINGS, HEROINES},
    ir::{Program, Value},
    vm::Vm,
};
use serde_json::json;
fn main() -> Result<(), String> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let p = Program::load(&root.join("local-data/story.json"))?;
    let mut cases = vec![json!({"id":"fresh","scores":{},"flags":{},"seen":[],"master":false})];
    for h in HEROINES {
        for (name, value) in [
            ("negative", json!(-3)),
            ("fraction", json!(2.9)),
            ("threshold-minus-one", json!(h.warm_threshold - 1)),
            ("threshold", json!(h.warm_threshold)),
            ("maximum", json!(h.maximum)),
            ("overflow", json!(h.maximum + 20)),
            ("integer-string", json!(" 8 ")),
            ("invalid-string", json!("abc")),
            ("null", json!(null)),
            ("bool", json!(true)),
        ] {
            cases.push(json!({"id":format!("{}-{name}",h.key),"scores":{h.variable:value},"flags":{},"seen":[],"master":false}));
        }
    }
    for e in ENDINGS {
        cases.push(json!({"id":format!("{}-flag",e.flag),"scores":{},"flags":{e.flag:1},"seen":[],"master":false}));
        cases.push(json!({"id":format!("{}-seen",e.flag),"scores":{},"flags":{},"seen":[e.label],"master":false}));
    }
    cases.push(json!({"id":"all-endings","scores":{},"flags":ENDINGS.iter().map(|e|(e.flag.to_owned(),json!(1))).collect::<serde_json::Map<_,_>>(),"seen":[],"master":false}));
    cases.push(json!({"id":"master","scores":{},"flags":{},"seen":[],"master":true}));
    let mut rows = Vec::new();
    for case in &cases {
        let mut vm = Vm::new(&p, "start")?;
        for (key, value) in case["scores"].as_object().unwrap() {
            vm.state.vars.insert(
                key.clone(),
                serde_json::from_value::<Value>(value.clone()).map_err(|e| e.to_string())?,
            );
        }
        for (key, value) in case["flags"].as_object().unwrap() {
            vm.global.vars.insert(
                format!("persistent.{key}"),
                serde_json::from_value::<Value>(value.clone()).map_err(|e| e.to_string())?,
            );
        }
        for label in case["seen"].as_array().unwrap() {
            vm.global.seen_labels.insert(label.as_str().unwrap().into());
        }
        vm.global.vars.insert(
            "persistent.unlock_all_routes".into(),
            Value::Bool(case["master"].as_bool().unwrap()),
        );
        for live in [false, true] {
            let profiles = (0..5)
                .map(|i| json!({"key":HEROINES[i].key,"state":affection::profile(&vm,i,live)}))
                .collect::<Vec<_>>();
            rows.push(json!({"id":case["id"],"live":live,"profiles":profiles,"cleared_count":vm.cleared_count(),"eclipse":vm.gate("is_tsukishoku_unlocked")}));
        }
    }
    let output =
        json!({"source_id":p.source_id,"heroines":HEROINES,"endings":ENDINGS,"cases":rows});
    for (name, value) in [
        ("affection-policy-cases.json", json!(cases)),
        ("affection-native.json", output),
    ] {
        std::fs::write(
            root.join("validation").join(name),
            serde_json::to_vec_pretty(&value).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
    }
    println!(
        "Exported {} states, {} live/menu rows",
        cases.len(),
        rows.len()
    );
    Ok(())
}
