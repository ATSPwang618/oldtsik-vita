use blueglass_native::ir::{Expr, Instruction, Op, Program, Value};
use blueglass_native::vm::{Event, Vm};
use std::collections::BTreeMap;
fn op(op: Op) -> Instruction {
    Instruction {
        file: "test.rpy".into(),
        line: 1,
        op,
    }
}
fn program(ops: Vec<Op>) -> Program {
    Program {
        version: 1,
        source_id: "test-identity".into(),
        labels: BTreeMap::from([("start".into(), 0)]),
        defaults: BTreeMap::from([("score".into(), Value::Number(0.0))]),
        ops: ops.into_iter().map(op).collect(),
        metadata: serde_json::Value::Null,
    }
}
#[test]
fn choice_and_conditional_execution() {
    let p = program(vec![
        Op::Set {
            name: "score".into(),
            value: Expr::Literal {
                value: Value::Number(3.0),
            },
        },
        Op::Text {
            text: "first".into(),
        },
        Op::Choice {
            items: vec![blueglass_native::ir::Choice {
                caption: "yes".into(),
                target: 3,
                condition: None,
            }],
        },
        Op::Text {
            text: "second".into(),
        },
        Op::End,
    ]);
    let mut vm = Vm::new(&p, "start").unwrap();
    assert_eq!(vm.run(&p).unwrap(), Event::Text("first".into()));
    assert_eq!(vm.run(&p).unwrap(), Event::Choice(vec!["yes".into()]));
    vm.choose(&p, 0).unwrap();
    assert_eq!(vm.run(&p).unwrap(), Event::Text("second".into()));
    assert_eq!(vm.number("score"), 3.0);
}
#[test]
fn rollback_restores_variables_stage_and_pc_not_global_seen() {
    let p = program(vec![
        Op::Text { text: "A".into() },
        Op::Set {
            name: "score".into(),
            value: Expr::Literal {
                value: Value::Number(7.0),
            },
        },
        Op::Text { text: "B".into() },
        Op::End,
    ]);
    let mut vm = Vm::new(&p, "start").unwrap();
    vm.run(&p).unwrap();
    vm.run(&p).unwrap();
    assert_eq!(vm.number("score"), 7.0);
    vm.rollback().unwrap();
    assert_eq!(vm.number("score"), 0.0);
    assert_eq!(vm.state.page, vec!["A".to_string()]);
}
#[test]
fn saves_reject_corruption_and_wrong_source() {
    let p = program(vec![Op::Text { text: "A".into() }, Op::End]);
    let vm = Vm::new(&p, "start").unwrap();
    let bytes = blueglass_native::save::encode(&p, &vm.state, "chapter").unwrap();
    let restored = blueglass_native::save::decode(&p, &bytes).unwrap();
    assert_eq!(restored.state.pc, 0);
    let mut broken = bytes.clone();
    let last = broken.len() - 4;
    broken[last] ^= 1;
    assert!(blueglass_native::save::decode(&p, &broken).is_err());
    let mut wrong = p.clone();
    wrong.source_id = "other".into();
    assert!(blueglass_native::save::decode(&wrong, &bytes).is_err());
}
#[test]
fn controller_focus_wraps_and_restores() {
    use blueglass_native::ui::{Input, Page, Ui};
    let mut ui = Ui::default();
    ui.input(Input::Down, 5);
    assert_eq!(ui.focus, 1);
    ui.open(Page::Settings);
    ui.input(Input::Down, 6);
    ui.back();
    assert_eq!(ui.focus, 1);
    ui.input(Input::Up, 5);
    ui.input(Input::Up, 5);
    assert_eq!(ui.focus, 4);
}
#[test]
fn cjk_wrap_preserves_text_and_closing_punctuation() {
    let lines =
        blueglass_native::text::wrap("这是月亮，真的。", 4, |s| s.chars().count() as i32);
    assert_eq!(lines.concat(), "这是月亮，真的。");
    assert!(lines
        .iter()
        .all(|l| !l.starts_with('，') && !l.starts_with('。')));
}
#[test]
fn inline_wait_tags_are_not_silently_lost() {
    let runs =
        blueglass_native::text::parse("白{color=#ff0000}红{/color}{w=0.5}尾{vspace=28}").unwrap();
    assert!(runs
        .iter()
        .any(|r| matches!(r,blueglass_native::text::Run::Wait(Some(t)) if *t==0.5)));
    assert!(blueglass_native::text::parse("{unknown}bad").is_err());
}
#[test]
fn stop_wave_does_not_stop_normal_bgm() {
    use blueglass_native::ir::*;
    let command = |name: &str, args: Vec<Value>| Op::Command {
        name: name.into(),
        args: args
            .into_iter()
            .map(|value| Expr::Literal { value })
            .collect(),
        kwargs: BTreeMap::new(),
    };
    let p = program(vec![
        command("tsuki_play_bgm", vec![Value::Text("01".into())]),
        command("tsuki_stop_wave", vec![]),
        Op::End,
    ]);
    let mut vm = Vm::new(&p, "start").unwrap();
    vm.run(&p).unwrap();
    vm.run(&p).unwrap();
    assert_eq!(vm.state.audio.music, Some("01".into()));
}
#[test]
fn repeated_effect_events_are_not_lost_after_four_channels() {
    let p = program(vec![
        Op::Command {
            name: "tsuki_play_se".into(),
            args: vec![Expr::Literal {
                value: Value::Text("se_01".into())
            }],
            kwargs: BTreeMap::new()
        };
        8
    ]);
    let mut vm = Vm::new(&p, "start").unwrap();
    for i in 1..=8 {
        vm.run(&p).unwrap();
        assert_eq!(vm.state.audio.serial, i);
    }
}
#[test]
fn loading_page_into_vm_preserves_rollback_anchor() {
    let p = program(vec![
        Op::Text { text: "A".into() },
        Op::Text { text: "B".into() },
        Op::End,
    ]);
    let mut vm = Vm::new(&p, "start").unwrap();
    vm.run(&p).unwrap();
    let saved = vm.state.clone();
    vm.run(&p).unwrap();
    vm.restore(saved);
    vm.run(&p).unwrap();
    vm.rollback().unwrap();
    assert_eq!(vm.state.page, vec!["A".to_owned()]);
}
#[test]
fn text_cursor_obeys_inline_wait_and_manual_release() {
    use blueglass_native::text::Cursor;
    let mut c = Cursor::new("前{w}后").unwrap();
    c.tick(1.0, 10.0);
    assert_eq!(c.visible(), 1);
    assert!(!c.confirm());
    c.tick(1.0, 10.0);
    assert_eq!(c.visible(), 2);
    assert!(c.confirm());
    let mut timed = Cursor::new("A{w=0.5}B").unwrap();
    timed.tick(0.11, 10.0);
    assert_eq!(timed.visible(), 1);
    timed.tick(0.2, 10.0);
    assert_eq!(timed.visible(), 1);
    timed.tick(0.5, 10.0);
    assert_eq!(timed.visible(), 2);
}
#[test]
fn stage_serialized_state_keeps_monochrome_and_tachi() {
    let command = |name: &str, args: Vec<&str>| Op::Command {
        name: name.into(),
        args: args
            .into_iter()
            .map(|s| Expr::Literal {
                value: Value::Text(s.into()),
            })
            .collect(),
        kwargs: BTreeMap::new(),
    };
    let p = program(vec![
        command("tsuki_ld", vec!["c", "stk_t01", "crossfade_fst"]),
        command("tsuki_monocro", vec!["#0000ff"]),
        Op::Text {
            text: "test".into(),
        },
        Op::End,
    ]);
    let mut vm = Vm::new(&p, "start").unwrap();
    vm.run(&p).unwrap();
    vm.run(&p).unwrap();
    vm.run(&p).unwrap();
    let saved = blueglass_native::save::decode(
        &p,
        &blueglass_native::save::encode(&p, &vm.state, "chapter").unwrap(),
    )
    .unwrap();
    assert_eq!(saved.state.stage.slots["c"], "stk_t01");
    assert_eq!(saved.state.stage.monochrome, Some("#0000ff".into()));
}
#[test]
fn cursor_trailing_wait_requires_release() {
    let mut c = blueglass_native::text::Cursor::new("A{w}").unwrap();
    c.tick(1.0, 30.0);
    assert!(!c.finished());
    assert!(!c.confirm());
    assert!(c.confirm());
}
#[test]
fn repeat_only_repeats_navigation_not_confirm() {
    use blueglass_native::ui::{Input, Repeat};
    let mut r = Repeat::default();
    assert_eq!(r.sample(Some(Input::Confirm), 0), Some(Input::Confirm));
    assert_eq!(r.sample(Some(Input::Confirm), 500), None);
    r.sample(None, 600);
    assert_eq!(r.sample(Some(Input::Down), 700), Some(Input::Down));
    assert_eq!(r.sample(Some(Input::Down), 800), None);
    assert_eq!(r.sample(Some(Input::Down), 1100), Some(Input::Down));
}
#[test]
fn no_invisible_choices_are_allowed() {
    let p = program(vec![
        Op::Choice {
            items: vec![blueglass_native::ir::Choice {
                caption: "hidden".into(),
                target: 1,
                condition: Some(Expr::Literal {
                    value: Value::Bool(false),
                }),
            }],
        },
        Op::End,
    ]);
    let mut v = Vm::new(&p, "start").unwrap();
    assert!(v.run(&p).is_err());
}

#[test]
fn unknown_ir_fields_and_invalid_ops_are_rejected() {
    let p = program(vec![Op::Text { text: "A".into() }, Op::End]);
    let mut json = serde_json::to_value(&p).unwrap();
    json["ops"][0]["op"]["unexpected"] = serde_json::Value::Bool(true);
    assert!(serde_json::from_value::<Program>(json).is_err());
    let mut bad = program(vec![
        Op::Set {
            name: "score".into(),
            value: Expr::Binary {
                op: "unknown".into(),
                left: Box::new(Expr::Literal {
                    value: Value::Number(1.0),
                }),
                right: Box::new(Expr::Literal {
                    value: Value::Number(2.0),
                }),
            },
        },
        Op::End,
    ]);
    assert!(bad.validate().is_err());
    bad.labels.insert("outside".into(), 300);
    assert!(bad.validate().is_err());
}
#[test]
fn global_progress_uses_checksum_and_source_identity() {
    use blueglass_native::save::{decode_document, encode_document};
    let global = blueglass_native::vm::Global::default();
    let bytes = encode_document("source-a", &global).unwrap();
    let _: blueglass_native::vm::Global = decode_document("source-a", &bytes).unwrap();
    assert!(decode_document::<blueglass_native::vm::Global>("source-b", &bytes).is_err());
    let mut broken = bytes;
    let n = broken.len();
    broken[n / 2] ^= 1;
    assert!(decode_document::<blueglass_native::vm::Global>("source-a", &broken).is_err());
}
#[test]
fn styled_text_keeps_inline_color_on_same_line_and_vspace() {
    use blueglass_native::text::layout;
    let lines = layout(
        &["白{color=#ff0000}红{/color}尾".to_owned()],
        100,
        10,
        usize::MAX,
        |s| s.chars().count() as i32,
    )
    .unwrap();
    assert_eq!(lines.len(), 1);
    assert_eq!(
        lines[0]
            .spans
            .iter()
            .map(|s| s.text.clone())
            .collect::<String>(),
        "白红尾"
    );
    assert_eq!(lines[0].spans[1].color, Some("#ff0000".into()));
    let spaced = layout(&["{vspace=40}月".into()], 100, 10, usize::MAX, |s| {
        s.chars().count() as i32
    })
    .unwrap();
    assert!(spaced.len() >= 3);
}

#[test]
fn chapter_queries_return_real_metadata_not_identifier_stubs() {
    let mut p = program(vec![Op::End]);
    p.metadata = serde_json::json!({"FLOWCHART_NODES":[{"id":"com_00","day":"DAY 1","title":"Moon","sub":"PROLOGUE"}]});
    let vm = Vm::new(&p, "start").unwrap();
    let node = Expr::Query {
        name: "get_flowchart_node".into(),
        args: vec![Expr::Literal {
            value: Value::Text("com_00".into()),
        }],
    };
    let name = vm
        .eval(&Expr::Query {
            name: "tsuki_format_save_name".into(),
            args: vec![node],
        })
        .unwrap();
    assert_eq!(name, Value::Text("DAY 1 · Moon".into()));
}
#[test]
fn trailing_wait_is_not_automatically_finished_at_last_glyph() {
    let mut cursor = blueglass_native::text::Cursor::new("A{w}").unwrap();
    cursor.tick(0.1, 10.0);
    assert!(!cursor.finished());
}

#[test]
fn rollback_choice_keeps_active_choice_and_previous_text() {
    let p = program(vec![
        Op::Text { text: "A".into() },
        Op::Choice {
            items: vec![blueglass_native::ir::Choice {
                caption: "yes".into(),
                target: 2,
                condition: None,
            }],
        },
        Op::Text { text: "B".into() },
        Op::End,
    ]);
    let mut vm = Vm::new(&p, "start").unwrap();
    vm.run(&p).unwrap();
    vm.run(&p).unwrap();
    vm.choose(&p, 0).unwrap();
    vm.run(&p).unwrap();
    vm.rollback().unwrap();
    assert!(vm.state.pending_choice.is_some());
    assert_eq!(vm.choices(&p).unwrap()[0].1, "yes");
}
#[test]
fn rollback_retains_older_text_after_save_restore() {
    let p = program(vec![
        Op::Text { text: "A".into() },
        Op::Text { text: "B".into() },
        Op::End,
    ]);
    let mut vm = Vm::new(&p, "start").unwrap();
    vm.run(&p).unwrap();
    vm.run(&p).unwrap();
    let bytes =
        blueglass_native::save::encode_with_history(&p, &vm.state, &vm.history, "B").unwrap();
    let saved = blueglass_native::save::decode(&p, &bytes).unwrap();
    let mut loaded = Vm::new(&p, "start").unwrap();
    loaded.restore_with_history(saved.state, saved.history);
    loaded.rollback().unwrap();
    assert_eq!(loaded.state.page, vec!["A".to_owned()]);
}

#[test]
fn corrupted_saved_cursor_is_rejected_even_with_valid_envelope_checksum() {
    let p = program(vec![Op::Text { text: "A".into() }, Op::End]);
    let mut vm = Vm::new(&p, "start").unwrap();
    vm.run(&p).unwrap();
    let mut cursor =
        serde_json::to_value(blueglass_native::text::Cursor::new("A").unwrap()).unwrap();
    cursor["visible"] = serde_json::json!(999);
    let bad: blueglass_native::text::Cursor = serde_json::from_value(cursor).unwrap();
    let reading = blueglass_native::save::ReadingState {
        cursor: Some(bad),
        interaction: Some(Event::Text("A".into())),
        remaining_ms: 0,
        display_page: 0,
    };
    let bytes = blueglass_native::save::encode_session(
        &p,
        &vm.state,
        &vm.history,
        "chapter",
        Some(reading),
    )
    .unwrap();
    assert!(blueglass_native::save::decode(&p, &bytes).is_err());
}
#[test]
fn transition_durations_match_reference_and_unknown_names_fail() {
    use blueglass_native::transition::Transition;
    for (name, seconds) in [
        ("crossfade_slw", 1.25),
        ("lshutter_fst", 0.35),
        ("rcartain_mid", 0.75),
        ("tscroll_slw", 1.10),
        ("nowaitdisp", 0.05),
        ("waitdisp", 0.0),
    ] {
        assert_eq!(
            Transition::parse(name).unwrap().seconds,
            seconds,
            "{}",
            name
        );
    }
    assert!(Transition::parse("invented_effect").is_err());
}

#[test]
fn unknown_transition_literal_in_ir_is_not_silently_rendered_as_dissolve() {
    let p = program(vec![
        Op::Command {
            name: "tsuki_bg".into(),
            args: vec![
                Expr::Literal {
                    value: Value::Text("bg_01a".into()),
                },
                Expr::Literal {
                    value: Value::Text("not_supported".into()),
                },
            ],
            kwargs: BTreeMap::new(),
        },
        Op::End,
    ]);
    assert!(p.validate().is_err());
}
#[test]
fn command_arity_and_unknown_slot_are_checked_before_execution() {
    let p = program(vec![
        Op::Command {
            name: "tsuki_ld".into(),
            args: vec![Expr::Literal {
                value: Value::Text("invalid".into()),
            }],
            kwargs: BTreeMap::new(),
        },
        Op::End,
    ]);
    assert!(p.validate().is_err());
}

#[test]
fn nvl_reveal_uses_final_line_breaks_and_preserves_wait_offsets() {
    use blueglass_native::text::{layout, Cursor};
    let raw = "AB {color=#ffffff}world{/color}\n\n月{w}{vspace=40}夜";
    let measure = |s: &str| s.chars().count() as i32;
    let full = layout(&[raw.to_owned()], 7, 10, usize::MAX, measure).unwrap();
    let partial = layout(&[raw.to_owned()], 7, 10, 5, measure).unwrap();
    assert_eq!(
        partial.len(),
        full.len(),
        "line boxes cannot reflow during reveal"
    );
    assert_eq!(
        partial[0]
            .spans
            .iter()
            .map(|s| s.text.as_str())
            .collect::<String>(),
        "AB "
    );
    assert_eq!(partial[1].spans[0].text, "wo");
    assert_eq!(partial[1].spans[0].color.as_deref(), Some("#ffffff"));
    assert_eq!(full.last().unwrap().reveal, Some((11, 12)));
    let mut cursor = Cursor::new("abcd{w}efgh{w=0.25}ij").unwrap();
    cursor.tick_to(2.0, 0.0, 4);
    assert_eq!(cursor.visible(), 4);
    assert!(!cursor.ready_at(4));
    assert!(!cursor.confirm_to(4));
    assert!(cursor.ready_at(4));
    cursor.tick_to(2.0, 0.0, 4);
    assert_eq!(
        cursor.visible(),
        4,
        "no glyph on the next screen is consumed"
    );
    cursor.tick_to(0.125, 0.0, 10);
    assert_eq!(cursor.visible(), 8);
    cursor.tick_to(0.125, 0.0, 10);
    assert!(cursor.finished());
}

#[test]
fn cjk_wrap_keeps_paired_punctuation_inside_line_width() {
    let input = "月光在「庭園。」真的？……";
    let lines = blueglass_native::text::wrap(input, 5, |s| s.chars().count() as i32);
    assert_eq!(lines.concat(), input);
    assert!(lines.iter().all(|line| line.chars().count() <= 5));
    assert!(lines
        .iter()
        .all(|line| !line.ends_with('「') && !line.starts_with(['」', '。', '？', '…'])));
}

#[test]
fn nvl_typography_tracks_between_glyphs_without_trailing_space() {
    use blueglass_native::text::{layout, tracked_width};
    let glyph = |_: char| 10;
    assert_eq!(tracked_width("", 2, glyph), 0);
    assert_eq!(tracked_width("月夜", 2, glyph), 22);
    let lines = layout(
        &["月{color=#ff0000}夜{/color}明".into()],
        23,
        40,
        usize::MAX,
        |s| tracked_width(s, 2, glyph),
    )
    .unwrap();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].spans.len(), 2);
    assert_eq!(lines[1].spans[0].text, "明");
}
