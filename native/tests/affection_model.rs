use blueglass_native::{affection::*, ir::*, vm::Vm};
use std::collections::BTreeMap;
fn vm() -> Vm {
    Vm::new(
        &Program {
            version: 1,
            source_id: "profile-test".into(),
            labels: BTreeMap::from([("start".into(), 0)]),
            defaults: BTreeMap::new(),
            metadata: serde_json::Value::Null,
            ops: vec![Instruction {
                file: "fixture".into(),
                line: 1,
                op: Op::End,
            }],
        },
        "start",
    )
    .unwrap()
}
#[test]
fn heroine_specific_caps_thresholds_and_menu_mask_match_reference() {
    let mut v = vm();
    for (i, h) in HEROINES.iter().enumerate() {
        v.state.vars.insert(
            h.variable.into(),
            Value::Number(h.warm_threshold as f64 - 1.0),
        );
        assert!(!profile(&v, i, true).warm);
        v.state
            .vars
            .insert(h.variable.into(), Value::Number(h.warm_threshold as f64));
        assert!(profile(&v, i, true).warm);
        v.state.vars.insert(h.variable.into(), Value::Number(999.0));
        let p = profile(&v, i, true);
        assert_eq!(p.value, 999);
        assert_eq!(p.fraction, 1.0, "only bar saturates, not displayed score");
        let p = profile(&v, i, false);
        assert_eq!(p.value, 0);
        assert!(!p.warm, "main menu must hide stale affection");
        assert!(!p.live);
    }
    assert_eq!(
        HEROINES.map(|h| (h.maximum, h.warm_threshold)),
        [(19, 8), (14, 6), (12, 5), (7, 4), (5, 3)]
    );
}
#[test]
fn ending_flags_and_seen_labels_warm_portraits_but_master_is_not_real_clear() {
    let mut v = vm();
    for (i, e) in ENDINGS.iter().enumerate() {
        v.global.vars.clear();
        v.global.seen_labels.clear();
        v.global
            .vars
            .insert(format!("persistent.{}", e.flag), Value::Number(1.0));
        assert!(cleared(&v, i));
        assert!(profile(&v, e.heroine, false).warm);
        assert_eq!(v.cleared_count(), 1);
        v.global.vars.clear();
        v.global.seen_labels.insert(e.label.into());
        assert!(cleared(&v, i));
        assert!(profile(&v, e.heroine, false).warm);
    }
    v.global.seen_labels.clear();
    v.global
        .vars
        .insert("persistent.unlock_all_routes".into(), Value::Bool(true));
    assert_eq!(v.cleared_count(), 0);
    for i in 0..9 {
        assert!(visible(&v, i));
        assert!(!cleared(&v, i));
    }
    for i in 0..5 {
        assert!(profile(&v, i, false).warm);
    }
}
#[test]
fn affection_conversion_matches_reference_int_and_nonnegative_fallback() {
    for (input, expected) in [
        (Value::Number(-3.0), 0),
        (Value::Number(6.9), 6),
        (Value::Text(" 8 ".into()), 8),
        (Value::Text("3.5".into()), 0),
        (Value::Null, 0),
        (Value::Bool(true), 1),
        (Value::Number(f64::NAN), 0),
    ] {
        assert_eq!(value(&input), expected);
    }
}
