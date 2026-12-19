use blueglass_native::{
    chart::{Chart, FILTERS},
    ir::*,
    vm::{Event, Vm},
};
use serde_json::json;
use std::collections::BTreeMap;
fn fixture() -> Program {
    let mut nodes = Vec::new();
    for (id, cat, seen, branch, mode) in [
        ("com_00", "common", "s20", "f20", "continue"),
        ("arc_01", "arc", "s42", "f42", "continue"),
        ("ext_07", "extra", "eclipse", "eclipse", "scene"),
    ] {
        nodes.push(json!({"id":id,"cat":cat,"day":"序章","title":"標題","sub":"DAY · TEST","seen_label":seen,"branch_label":branch,"mode":mode,"thumb":"images/bg/cmo_01.webp","cast":"远野志贵、苍崎青子","desc":"梗概","branch_info":"分支","preset":{"ark_regard":3}}));
    }
    let names = ["f20", "s20", "f42", "s42", "eclipse", "untracked"];
    let mut labels = BTreeMap::new();
    let mut ops = Vec::new();
    for name in names {
        labels.insert(name.into(), ops.len());
        for op in [
            Op::Label { name: name.into() },
            Op::Text { text: name.into() },
            Op::Return,
        ] {
            ops.push(Instruction {
                file: "fixture.rpy".into(),
                line: 1,
                op,
            });
        }
    }
    Program {
        version: 1,
        source_id: "chart-model-v1".into(),
        defaults: BTreeMap::new(),
        labels,
        ops,
        metadata: json!({"FLOWCHART_NODES":nodes,"FC_MASTER_EDGES":[["com_00","arc_01","split"],["arc_01","ext_07","eclipse"]],"FC_EN_DETAILS":{"com_00":["PROLOGUE","The Blue Glasses","English summary","English branch"]}}),
    }
}
#[test]
fn unlock_policy_handles_prologue_branch_seen_eclipse_and_missing_labels() {
    let mut p = fixture();
    let chart = Chart::from_metadata(&p.metadata).unwrap();
    let mut vm = Vm::new(&p, "f20").unwrap();
    assert!(chart.unlocked(0, &p, &vm));
    assert!(!chart.unlocked(1, &p, &vm));
    vm.global.seen_labels.insert("f42".into());
    assert!(chart.unlocked(1, &p, &vm));
    vm.global.seen_labels.insert("eclipse".into());
    assert!(chart.unlocked(2, &p, &vm));
    vm.global
        .vars
        .insert("persistent.unlock_all_routes".into(), Value::Bool(true));
    p.labels.remove("s42");
    assert!(
        !chart.unlocked(1, &p, &vm),
        "availability must be checked before master unlock"
    );
}
#[test]
fn eclipse_opens_for_nine_endings_without_having_seen_eclipse() {
    let p = fixture();
    let chart = Chart::from_metadata(&p.metadata).unwrap();
    let mut vm = Vm::new(&p, "f20").unwrap();
    for key in [
        "clear_ark_true",
        "clear_ark_good",
        "clear_ciel_true",
        "clear_ciel_good",
        "clear_akiha_true",
        "clear_akiha_good",
        "clear_hisui_true",
        "clear_hisui_good",
        "clear_kohaku_true",
    ] {
        vm.global
            .vars
            .insert(format!("persistent.{key}"), Value::Number(1.0));
    }
    assert_eq!(vm.cleared_count(), 9);
    assert!(chart.unlocked(2, &p, &vm));
}
#[test]
fn filters_neighbors_and_bilingual_fields_preserve_original_data() {
    let p = fixture();
    let c = Chart::from_metadata(&p.metadata).unwrap();
    assert_eq!(c.incoming(2), vec![1]);
    assert_eq!(c.outgoing(0), vec![1]);
    assert_eq!(c.indices(0), vec![0, 1, 2]);
    let near = FILTERS.iter().position(|f| f.key == "near").unwrap();
    assert_eq!(c.indices(near), vec![0, 1]);
    let far = FILTERS.iter().position(|f| f.key == "far").unwrap();
    assert!(
        c.indices(far).is_empty(),
        "Far Side includes the midnight gate, not every common scene"
    );
    assert_eq!(c.fields(0, true).title, "The Blue Glasses");
    assert_eq!(c.fields(0, false).title, "標題");
    assert_eq!(c.cast(0, true), "Shiki Tohno, Aoko Aozaki");
    assert_eq!(c.nodes[0].preset["ark_regard"], Value::Number(3.0));
}
#[test]
fn vm_tracks_current_node_before_snapshot_and_restores_it_after_rollback_and_load() {
    let p = fixture();
    let mut vm = Vm::new(&p, "f20").unwrap();
    assert!(matches!(vm.run(&p).unwrap(), Event::Text(_)));
    assert_eq!(vm.get("current_fc_node_id"), Value::Text("com_00".into()));
    vm.state.pc = p.labels["f42"];
    assert!(matches!(vm.run(&p).unwrap(), Event::Text(_)));
    assert_eq!(vm.get("current_fc_node_id"), Value::Text("arc_01".into()));
    let bytes =
        blueglass_native::save::encode_with_history(&p, &vm.state, &vm.history, "chapter").unwrap();
    let saved = blueglass_native::save::decode(&p, &bytes).unwrap();
    vm.restore_with_history(saved.state, saved.history);
    assert_eq!(vm.get("current_fc_node_id"), Value::Text("arc_01".into()));
    vm.rollback().unwrap();
    assert_eq!(vm.get("current_fc_node_id"), Value::Text("com_00".into()));
}
#[test]
fn invalid_edges_ids_and_modes_fail_instead_of_silently_dropping_nodes() {
    let mut p = fixture();
    p.metadata["FC_MASTER_EDGES"][0][1] = json!("missing");
    assert!(Chart::from_metadata(&p.metadata).is_err());
    let mut p = fixture();
    p.metadata["FLOWCHART_NODES"][1]["id"] = json!("com_00");
    assert!(Chart::from_metadata(&p.metadata).is_err());
    let mut p = fixture();
    p.metadata["FLOWCHART_NODES"][1]["mode"] = json!("unknown");
    assert!(Chart::from_metadata(&p.metadata).is_err());
}

#[test]
fn epilogue_callback_aliases_override_and_unmapped_labels_keep_current_node() {
    let mut p = fixture();
    p.metadata["FLOWCHART_NODES"][1]["id"] = json!("arc_09");
    let start = p.ops.len();
    p.labels.insert("f520".into(), start);
    for op in [
        Op::Label {
            name: "f520".into(),
        },
        Op::Text {
            text: "ending".into(),
        },
        Op::Label {
            name: "untracked".into(),
        },
        Op::Text {
            text: "still ending".into(),
        },
        Op::Return,
    ] {
        p.ops.push(Instruction {
            file: "fixture.rpy".into(),
            line: 1,
            op,
        });
    }
    let mut vm = Vm::new(&p, "f520").unwrap();
    vm.run(&p).unwrap();
    assert_eq!(vm.get("current_fc_node_id"), Value::Text("arc_09".into()));
    assert!(vm.get("save_name").text().contains("標題"));
    vm.run(&p).unwrap();
    assert_eq!(vm.get("current_fc_node_id"), Value::Text("arc_09".into()));
}
