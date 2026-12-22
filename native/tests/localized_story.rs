use blueglass_native::{
    ir::{Choice, Instruction, Op, Program},
    localized_story::{Catalogue, Language},
};
use serde_json::{json, Value};

fn program() -> Program {
    Program {
        version: 1,
        source_id: "fixture-source".into(),
        defaults: Default::default(),
        labels: [("start".into(), 0)].into(),
        metadata: Value::Null,
        ops: [
            Op::Label {
                name: "start".into(),
            },
            Op::Text {
                text: "原文{w=0.2}後半".into(),
            },
            Op::Choice {
                items: vec![Choice {
                    caption: "原選項".into(),
                    target: 3,
                    condition: None,
                }],
            },
            Op::End,
        ]
        .into_iter()
        .enumerate()
        .map(|(line, op)| Instruction {
            file: "fixture".into(),
            line,
            op,
        })
        .collect(),
    }
}

fn contents() -> Value {
    json!({"version":1, "source_id":"fixture-source", "language":"en",
           "dialogue":[{"pc":1,"text":"First.\n{w=0.2}Second."}],
           "choices":[{"pc":2,"item":0,"target":3,"text":"Choose"}], "ui":{}})
}

#[test]
fn full_catalogue_roundtrips_text_without_changing_pc_or_control_flow() {
    let mut base = program();
    let mut cat = Catalogue::decode(
        &base,
        Language::English,
        &serde_json::to_vec(&contents()).unwrap(),
    )
    .unwrap();
    let identity = base.source_id.clone();
    cat.swap(&mut base).unwrap();
    assert_eq!(base.source_id, identity);
    assert_eq!(
        base.ops[1].op,
        Op::Text {
            text: "First.\n{w=0.2}Second.".into()
        }
    );
    let Op::Choice { items } = &base.ops[2].op else {
        panic!("choice lost")
    };
    assert_eq!((items[0].caption.as_str(), items[0].target), ("Choose", 3));
    cat.swap(&mut base).unwrap();
    assert_eq!(
        serde_json::to_value(base).unwrap(),
        serde_json::to_value(program()).unwrap()
    );
}

#[test]
fn wrong_version_missing_rows_wrong_targets_and_bad_markers_are_rejected() {
    let cases = [
        ("source_id", json!("other")),
        ("language", json!("ja")),
        ("ui", json!({"讀取存檔 %slot%？":"Load?"})),
        ("ui", json!({"讀取存檔 %slot%？":"Load %slot% or %slot%?"})),
        ("ui", json!({"確認":"Confirm %slot%"})),
        ("dialogue", json!([])),
        ("dialogue", json!([{"pc":1,"text":"no wait"}])),
        ("dialogue", json!([{"pc":1,"text":"Hello\t{w=0.2}"}])),
        ("dialogue", json!([{"pc":1,"text":"{w=0.2}"}])),
        ("dialogue", json!([{"pc":1,"text":"Unexpected }{w=0.2}"}])),
        ("choices", json!([])),
        (
            "choices",
            json!([{"pc":2,"item":0,"target":0,"text":"Choose"}]),
        ),
        (
            "choices",
            json!([{"pc":2,"item":0,"target":3,"text":"A\nB"}]),
        ),
    ];
    for (field, value) in cases {
        let mut payload = contents();
        payload[field] = value;
        assert!(
            Catalogue::decode(
                &program(),
                Language::English,
                &serde_json::to_vec(&payload).unwrap()
            )
            .is_err(),
            "invalid {field} accepted"
        );
    }
}

#[test]
fn duplicate_rows_and_incomplete_ui_are_rejected_without_mutating_program() {
    let base = program();
    let mut duplicate = contents();
    duplicate["dialogue"] = json!([
        {"pc":1,"text":"First.\n{w=0.2}Second."},
        {"pc":1,"text":"Duplicate."}
    ]);
    let before = serde_json::to_value(&base).unwrap();
    assert!(Catalogue::decode(
        &base,
        Language::English,
        &serde_json::to_vec(&duplicate).unwrap()
    )
    .is_err());
    assert_eq!(serde_json::to_value(&base).unwrap(), before);

    let mut invalid_ui = contents();
    invalid_ui["ui"] = json!({"Caption": "bad\tcaption"});
    assert!(Catalogue::decode(
        &base,
        Language::English,
        &serde_json::to_vec(&invalid_ui).unwrap()
    )
    .is_err());
    assert_eq!(serde_json::to_value(base).unwrap(), before);
}

/// Use either the private VM fixture or the exact PAK a player would load.
#[test]
#[ignore = "requires BG_REVIEWED_LANGUAGE_SLICE or BG_REVIEWED_LANGUAGE_PAK; full host VM regression"]
fn supplied_reviewed_opening_roundtrips_real_source_prose() {
    use blueglass_native::vm::{Event, Vm};
    use blueglass_native::{pak::Data, story_overlay};
    let slice = std::env::var_os("BG_REVIEWED_LANGUAGE_SLICE");
    let root = std::env::var_os("BG_REVIEWED_LANGUAGE_PAK");
    let (mut program, pack, fixture) = match (root, slice) {
        (Some(root), None) => {
            let root = std::path::Path::new(&root);
            let data = Data::open(root).unwrap();
            assert!(data.packed());
            let mut p: Program =
                serde_json::from_slice(&data.read("story.json", 32 * 1024 * 1024).unwrap())
                    .unwrap();
            assert!(!p.source_id.starts_with("test-slice:"));
            let patch = story_overlay::apply_local(&mut p, root).unwrap();
            assert!(patch.dialogue_count > 0);
            (p, Some(data), Value::Null)
        }
        (None, Some(path)) => {
            let mut fixture: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
            let p: Program = serde_json::from_value(fixture["program"].take()).unwrap();
            assert!(p.source_id.starts_with("test-slice:"));
            (p, None, fixture)
        }
        _ => panic!("set exactly one of BG_REVIEWED_LANGUAGE_PAK and BG_REVIEWED_LANGUAGE_SLICE"),
    };
    assert!(program.ops.iter().all(|row| row.file != "test-boundary"));
    program.validate().unwrap();
    let original = program.clone();
    let text_count = program
        .ops
        .iter()
        .filter(|row| matches!(row.op, Op::Text { .. }))
        .count();
    assert_eq!(text_count, 62886);
    // Each step starts at an already reached choice. Do not jump directly
    // into its target: the VM must follow gates, calls, and returns itself.
    type StepEvent = (usize, usize, std::mem::Discriminant<Event>);
    fn follow(
        p: &Program,
        vm: &mut Vm,
        events: &mut Vec<StepEvent>,
        choices: &mut Vec<(usize, usize)>,
        selection: (usize, usize),
        next: Option<usize>,
        expected: &[(&str, usize)],
    ) {
        let (pc, pick) = selection;
        assert_eq!(vm.state.pending_choice, Some(pc));
        let before = vm.global.read.len();
        vm.choose(p, pick).unwrap();
        assert_eq!(vm.state.pc, pc + 1 + 2 * pick);
        choices.push((pc, vm.state.pc));
        let mut done = false;
        for _ in 0..6000 {
            let event = vm.run(p).unwrap();
            events.push((
                vm.state.pc,
                vm.state.page.len(),
                std::mem::discriminant(&event),
            ));
            match event {
                Event::Text(ref line) => {
                    assert!(!line.contains(['@', '|', '`']) && !line.contains("!w"));
                    assert_eq!(vm.state.page.last(), Some(line));
                }
                Event::Choice(items) => {
                    assert!(next.is_some() && !items.is_empty());
                    assert_eq!(vm.state.pending_choice, next, "after {selection:?}");
                    done = true;
                    break;
                }
                Event::End => {
                    assert!(
                        next.is_none() && vm.global.seen_labels.contains("endofplay"),
                        "unexpected end after {selection:?} at {}",
                        vm.state.pc
                    );
                    assert_eq!(vm.state.pc, 5577);
                    done = true;
                    break;
                }
                _ => (),
            }
        }
        assert!(done, "run budget exceeded after {selection:?}");
        let mut rows = before;
        for &(label, count) in expected {
            assert!(
                vm.global.seen_labels.contains(label),
                "missing {label} after {selection:?}"
            );
            rows += count;
        }
        assert_eq!(vm.global.read.len(), rows, "text count after {selection:?}");
    }
    // Compare emitted event types, original PCs and page resets, not word lengths.
    // gate 0 = fresh, 1 = cleared, 2 = Hisui unlocked. No player data is loaded.
    #[derive(Debug, Clone, Copy)]
    enum Ending {
        Ciel(usize, usize),
        Arc(usize, usize),
        Akiha(usize, usize),
        Hisui(usize, usize),
        Kohaku(usize, usize),
    }
    let trace = |p: &Program,
                 (first, lunch, school, gate, memory): (usize, usize, usize, usize, usize),
                 evening: usize,
                 night_choice: Option<usize>,
                 alternate: bool,
                 ending: Option<Ending>,
                 lang: &str| {
        let (akiha_path, hisui_path) = match ending {
            Some(Ending::Akiha(path, skip)) => (Some((path, skip)), None),
            Some(Ending::Hisui(path, skip)) => (None, Some((path, skip))),
            Some(Ending::Arc(..) | Ending::Kohaku(..) | Ending::Ciel(..)) | None => (None, None),
        };
        let ciel_path = if let Some(Ending::Ciel(path, _)) = ending {
            Some(path)
        } else {
            None
        };
        let mut vm = Vm::new(p, "start").unwrap();
        vm.global.vars.insert(
            "persistent.ui_lang".into(),
            blueglass_native::ir::Value::Text(lang.into()),
        );
        if matches!(ending, Some(Ending::Arc(10 | 11, _))) {
            vm.global.vars.insert(
                "persistent.ark_normalcleared".into(),
                blueglass_native::ir::Value::Number(1.0),
            );
        }
        if gate != 0 {
            vm.global.vars.insert(
                if gate == 1 {
                    "persistent.cleared"
                } else {
                    "persistent.clear_hisui"
                }
                .into(),
                blueglass_native::ir::Value::Number(1.0),
            );
        }
        if night_choice.is_some() {
            // Test the route gate without granting unrelated global unlocks.
            vm.global.vars.insert(
                "persistent.clear_ark".into(),
                blueglass_native::ir::Value::Number(1.0),
            );
        }
        let mut choices = vec![];
        let mut events = vec![];
        for _ in 0..4500 {
            let event = vm.run(p).unwrap();
            events.push((
                vm.state.pc,
                vm.state.page.len(),
                std::mem::discriminant(&event),
            ));
            match event {
                Event::Text(ref text) => {
                    assert!(!text.contains(['@', '|', '`']));
                    assert_eq!(vm.state.page.last(), Some(text));
                }
                Event::Choice(items) => {
                    let pc = vm.state.pending_choice.unwrap();
                    let pick = match choices.len() {
                        0 => first,
                        1 => lunch,
                        2 => {
                            assert_eq!((pc, items.len()), (5635, 2));
                            school
                        }
                        3 if gate != 0 => {
                            assert_eq!(
                                (pc, items.len()),
                                if gate == 1 { (5675, 2) } else { (5682, 3) }
                            );
                            memory
                        }
                        _ => {
                            assert_eq!((pc, items.len()), (5708, 3));
                            break;
                        }
                    };
                    assert!(!items[pick].is_empty());
                    vm.choose(p, pick).unwrap();
                    choices.push((pc, vm.state.pc));
                }
                Event::End => panic!("opening ended before the evening choice"),
                _ => (),
            }
        }
        assert_eq!(choices.len(), 3 + usize::from(gate != 0));
        assert_eq!(choices[0], (5579, if first == 0 { 5580 } else { 5582 }));
        assert_eq!(choices[1].0, if first == 0 { 5605 } else { 5596 });
        assert_eq!(choices[2], (5635, 5636 + school * 2));
        assert_eq!(vm.state.pending_choice, Some(5708));
        let lunch_scene = [["s28", "s29", "s30"], ["s25", "s26", "s27"]][first][lunch];
        assert!(vm.global.seen_labels.contains(lunch_scene));
        let akiha = if first == 0 {
            1 + usize::from(lunch == 2)
        } else {
            0
        };
        let ciel = if first == 1 {
            1 + usize::from(lunch == 2)
        } else {
            0
        };
        let school_rows = if school == 1 {
            assert!(vm.global.seen_labels.contains("s33"));
            assert!(vm
                .global
                .seen_labels
                .contains(if ciel == 2 { "s34" } else { "s89" }));
            42 + if ciel == 2 { 57 } else { 36 }
        } else if akiha > 0 {
            assert!(vm
                .global
                .seen_labels
                .contains(if akiha == 2 { "s35" } else { "s502" }));
            158
        } else {
            0
        };
        assert_eq!(vm.number("flg6"), f64::from(school == 0 && akiha > 0));
        assert_eq!(
            vm.number("akiha_regard"),
            akiha as f64 + f64::from(gate != 0 && memory == 0)
        );
        assert_eq!(
            vm.number("ciel_regard"),
            ciel as f64 + f64::from(school == 1 && ciel == 2)
        );
        assert_eq!(
            vm.number("hisui_regard"),
            if memory == 1 { 2.0 } else { 0.0 }
        );
        assert_eq!(
            vm.number("kohaku_regard"),
            if memory == 2 { 3.0 } else { 0.0 }
        );
        assert!(vm.global.seen_labels.contains(["s36", "s37", "s201"][gate]));
        if memory != 0 {
            assert!(vm
                .global
                .seen_labels
                .contains(if memory == 1 { "s39" } else { "s202" }));
        }
        assert!(vm
            .global
            .seen_labels
            .contains(if memory == 0 { "s40" } else { "s41" }));
        assert!(vm.global.seen_labels.contains("s42"));
        let lunch_rows = [[129, 123, 167], [60, 55, 273]][first][lunch];
        assert!(vm.global.seen_labels.contains("openning"));
        let opening = 48 + 340 + [185, 166][first] + 2 + lunch_rows + 29;
        let mansion = [19, 23, 23][gate] + [250, 47 + 256, 51 + 256][memory] + 10;
        assert_eq!(vm.global.read.len(), opening + school_rows + mansion);
        // The three evening choices feed different night scenes. With a prior
        // near-side clear the sleep option also tests ties between heroines.
        vm.choose(p, evening).unwrap();
        choices.push((5708, vm.state.pc));
        assert_eq!(vm.state.pc, 5709 + 2 * evening);
        let dogs = school == 0 && akiha > 0;
        let mut saw_night_choice = false;
        for _ in 0..2000 {
            let event = vm.run(p).unwrap();
            events.push((
                vm.state.pc,
                vm.state.page.len(),
                std::mem::discriminant(&event),
            ));
            match event {
                Event::Text(ref line) => {
                    assert!(!line.contains(['@', '|', '`']));
                    assert_eq!(vm.state.page.last(), Some(line));
                }
                Event::Choice(items) if vm.state.pending_choice == Some(5736) => {
                    assert!(dogs && !saw_night_choice);
                    assert_eq!(items.len(), 2);
                    saw_night_choice = true;
                    let pick = night_choice.expect("unexpected sleep choice");
                    vm.choose(p, pick).unwrap();
                    choices.push((5736, vm.state.pc));
                    assert_eq!(vm.state.pc, 5737 + 2 * pick);
                }
                Event::Choice(items) => {
                    assert_eq!(items.len(), 3);
                    break;
                }
                Event::End => panic!("unreviewed night scene at {}", vm.state.pc),
                _ => (),
            }
        }
        assert_eq!(saw_night_choice, dogs && night_choice.is_some());
        assert!(vm
            .global
            .seen_labels
            .contains(["s43", "s44", "s45"][evening]));
        assert!(vm
            .global
            .seen_labels
            .contains(if dogs { "s46" } else { "s47" }));
        let akiha = akiha + usize::from(gate != 0 && memory == 0) + usize::from(evening == 0);
        let hisui = 2 * usize::from(memory == 1) + usize::from(evening == 1);
        let kohaku = 3 * usize::from(memory == 2);
        assert_eq!(vm.number("akiha_regard"), akiha as f64);
        assert_eq!(vm.number("hisui_regard"), hisui as f64);
        let sleep = dogs && night_choice == Some(1);
        let (night, morning, menu, rows) = if !sleep {
            ("s47a", "s51", 5765, 99 + 89)
        } else if hisui > akiha.max(kohaku) {
            ("s49", "s205", 5851, 46 + 63)
        } else if kohaku > akiha.max(hisui) {
            ("s203", "s205", 5851, 43 + 63)
        } else {
            ("s48", "s204", 5842, 42 + 53)
        };
        assert_eq!(vm.state.pending_choice, Some(menu));
        assert!(vm.global.seen_labels.contains(night));
        assert!(vm.global.seen_labels.contains(morning));
        assert_eq!(vm.number("ark_regard"), if sleep { 0.0 } else { 3.0 });
        assert_eq!(vm.number("flgP"), f64::from(menu == 5842));
        assert_eq!(
            vm.global.read.len(),
            opening + school_rows + mansion + [220, 117, 190][evening] + 27 + rows
        );
        // Resume the same VM after each of the three morning menus. Vary
        // greetings and the classroom question across the opening paths.
        let greeting = (lunch + evening) % 3;
        let question = (lunch + gate + evening) % 2;
        vm.choose(p, greeting).unwrap();
        choices.push((menu, vm.state.pc));
        assert_eq!(vm.state.pc, menu + 1 + greeting * 2);
        let before_school = vm.global.read.len();
        let high_ciel = ciel == 2 && school == 1;
        let stop = if sleep { 5924 } else { 5820 };
        let lunch2 = if high_ciel { evening } else { evening % 2 };
        let go_home = menu == 5851 && question == 1;
        let home_visit = (evening + memory) % 3;
        for _ in 0..2400 {
            let event = vm.run(p).unwrap();
            events.push((
                vm.state.pc,
                vm.state.page.len(),
                std::mem::discriminant(&event),
            ));
            match event {
                Event::Text(ref line) => {
                    assert!(!line.contains(['@', '|', '`']));
                    assert_eq!(vm.state.page.last(), Some(line));
                }
                Event::Choice(items) => {
                    let pc = vm.state.pending_choice.unwrap();
                    if pc == stop {
                        assert_eq!(items.len(), 2);
                        break;
                    }
                    assert_eq!(items.len(), if matches!(pc, 5794 | 5901) { 3 } else { 2 });
                    let pick = match pc {
                        5787 if !sleep && !high_ciel => lunch2,
                        5794 if !sleep && high_ciel => lunch2,
                        5871 if sleep => question,
                        5894 if menu == 5851 => usize::from(go_home),
                        5901 if go_home => home_visit,
                        _ => panic!("unexpected school menu {pc}"),
                    };
                    vm.choose(p, pick).unwrap();
                    assert_eq!(vm.state.pc, pc + 1 + 2 * pick);
                    choices.push((pc, vm.state.pc));
                }
                Event::End => panic!("unreviewed school scene at {}", vm.state.pc),
                _ => (),
            }
        }
        assert_eq!(vm.state.pending_choice, Some(stop));
        let school_text = if sleep {
            assert!(vm
                .global
                .seen_labels
                .contains(["s304", "s123", "s124"][greeting]));
            assert!(vm.global.seen_labels.contains(["s207", "s208"][question]));
            assert!(vm
                .global
                .seen_labels
                .contains(if menu == 5842 { "s209" } else { "s210" }));
            let afternoon = if go_home {
                assert!(vm
                    .global
                    .seen_labels
                    .contains(["s214", "s213", "s215"][home_visit]));
                assert!(vm.global.seen_labels.contains("s216"));
                95 + [59, 80, 3][home_visit] + 124
            } else {
                assert!(vm.global.seen_labels.contains("s209a"));
                258
            };
            assert_eq!(
                vm.number("hisui_regard"),
                (hisui + usize::from(go_home && home_visit == 0)) as f64
            );
            assert_eq!(
                vm.number("akiha_regard"),
                (akiha + usize::from(greeting == 0)) as f64
            );
            assert_eq!(
                vm.number("kohaku_regard"),
                (kohaku + usize::from(greeting == 1) + usize::from(go_home && home_visit == 1))
                    as f64
            );
            [14, 30, 10][greeting]
                + 155
                + [13, 6][question]
                + if menu == 5842 { 21 } else { 22 }
                + afternoon
                + 23
        } else {
            assert!(vm
                .global
                .seen_labels
                .contains(["s54", "s55", "s56"][greeting]));
            assert!(vm.global.read.contains(&724));
            assert!(vm
                .global
                .seen_labels
                .contains(if high_ciel { "s59" } else { "s58" }));
            let lunch_scene = if high_ciel {
                ["s62", "s63", "s64"][lunch2]
            } else {
                ["s60", "s61"][lunch2]
            };
            assert!(vm.global.seen_labels.contains(lunch_scene));
            assert!(vm.global.seen_labels.contains("s65"));
            assert_eq!(vm.number("flg1"), f64::from(lunch2 == 2));
            assert_eq!(
                vm.number("ciel_regard"),
                (ciel + usize::from(high_ciel) + usize::from(lunch2 == 2)) as f64
            );
            [19, 33, 13][greeting] + 247 + 3 + [7, 9, 79][lunch2] + 261
        };
        assert_eq!(vm.global.read.len(), before_school + school_text);
        if !sleep {
            let before = vm.global.read.len();
            let response = (memory + gate + lunch) % 2;
            let prior = vm.number("ciel_regard");
            let rescued = prior >= [4.0, 2.0][response];
            let topic = (evening + lunch) % 3;
            vm.choose(p, response).unwrap();
            choices.push((5820, vm.state.pc));
            assert_eq!(vm.state.pc, 5821 + 2 * response);
            let mut breakfast = false;
            for _ in 0..3000 {
                let event = vm.run(p).unwrap();
                events.push((
                    vm.state.pc,
                    vm.state.page.len(),
                    std::mem::discriminant(&event),
                ));
                match event {
                    Event::Choice(items) => {
                        let pc = vm.state.pending_choice.unwrap();
                        assert_eq!(items.len(), 3);
                        if pc == 5978 {
                            break;
                        }
                        assert_eq!(pc, 5953);
                        assert!(!rescued && !breakfast);
                        breakfast = true;
                        vm.choose(p, topic).unwrap();
                        choices.push((pc, vm.state.pc));
                        assert_eq!(vm.state.pc, 5954 + topic * 2);
                    }
                    Event::Text(ref line) => {
                        assert!(!line.contains(['@', '|', '`']));
                        assert_eq!(vm.state.page.last(), Some(line));
                    }
                    Event::End => panic!("unexpected stop at {} before day 3", vm.state.pc),
                    _ => (),
                }
            }
            assert_eq!(vm.state.pending_choice, Some(5978));
            assert_eq!(breakfast, !rescued);
            assert_eq!(vm.number("flg2"), f64::from(rescued));
            assert_eq!(
                vm.number("ciel_regard"),
                prior + if rescued { 2.0 } else { 0.0 }
            );
            let rows = if rescued {
                assert!(
                    vm.global.seen_labels.contains("s68") && vm.global.seen_labels.contains("s74")
                );
                405 + 304
            } else {
                assert!(vm.global.seen_labels.contains(["s66", "s67"][response]));
                assert!(vm.global.seen_labels.contains(["s70", "s71", "s72"][topic]));
                assert!(vm.global.seen_labels.contains("s73"));
                [184, 193][response] + 131 + [20, 7, 13][topic] + 209
            };
            assert!(vm.global.seen_labels.contains("s75"));
            assert_eq!(vm.global.read.len(), before + rows + 210);
        }
        if !sleep {
            let offer = (lunch + memory + evening) % 3;
            let escape = (first + gate + school + evening) % 2;
            let reconsider = (memory + first + lunch) % 2;
            let mut expected = vec![(["s76", "s77", "s78"][offer], [42, 74, 86][offer])];
            if vm.number("flg2") > 0.0 {
                expected.push(("s79", 12));
            }
            expected.push(("s80", 44));
            follow(
                p,
                &mut vm,
                &mut events,
                &mut choices,
                (5978, offer),
                Some(6007),
                &expected,
            );
            assert_eq!(vm.number("flg3"), f64::from(offer == 2));
            let ark = 3.0 + f64::from(offer == 0);
            assert_eq!(vm.number("ark_regard"), ark);
            if escape == 1 {
                follow(
                    p,
                    &mut vm,
                    &mut events,
                    &mut choices,
                    (6007, 1),
                    Some(6015),
                    &[("s81", 328)],
                );
                let glasses = (gate + memory) % 2;
                follow(
                    p,
                    &mut vm,
                    &mut events,
                    &mut choices,
                    (6015, glasses),
                    Some(6054),
                    &[(["s82", "s83"][glasses], [21, 14][glasses]), ("s88", 142)],
                );
                assert_eq!(vm.number("ark_regard"), ark + 1.0 + f64::from(glasses == 0));
            } else {
                if offer == 2 {
                    follow(
                        p,
                        &mut vm,
                        &mut events,
                        &mut choices,
                        (6007, 0),
                        Some(6041),
                        &[("s84", 46), ("s86", 35), ("f86", 1)],
                    );
                } else {
                    follow(
                        p,
                        &mut vm,
                        &mut events,
                        &mut choices,
                        (6007, 0),
                        Some(6032),
                        &[("s84", 46)],
                    );
                    if reconsider == 0 {
                        follow(
                            p,
                            &mut vm,
                            &mut events,
                            &mut choices,
                            (6032, 0),
                            Some(6041),
                            &[("s86", 35), ("f86", 1)],
                        );
                    } else {
                        follow(
                            p,
                            &mut vm,
                            &mut events,
                            &mut choices,
                            (6032, 1),
                            Some(6054),
                            &[("s87", 307), ("s88", 142)],
                        );
                    }
                }
                assert_eq!(vm.number("ark_regard"), ark - 1.0);
            }
            if vm.state.pending_choice == Some(6054) {
                let favor_ciel = vm.number("ciel_regard") > vm.number("ark_regard");
                // Keep the narrow Ciel-without-rescue branch reachable. In a tie
                // the Chinese condition is strictly greater, not greater or equal.
                let stay = !favor_ciel && (lunch + school + memory) % 2 == 1;
                let (destination, scenes) = if stay {
                    (6073, vec![("s85", 31), ("f85", 1)])
                } else if !favor_ciel {
                    (6185, vec![("s90", 377), ("s94", 393)])
                } else if vm.number("flg2") == 0.0 {
                    (6085, vec![("s91", 219), ("s92", 9), ("f92", 1)])
                } else {
                    (6206, vec![("s91", 219), ("s93", 265), ("s98", 319)])
                };
                follow(
                    p,
                    &mut vm,
                    &mut events,
                    &mut choices,
                    (6054, usize::from(stay)),
                    Some(destination),
                    &scenes,
                );
                if matches!(destination, 6185 | 6206) {
                    let fight = (gate + evening) % 2;
                    let before = vm.number("ark_regard");
                    follow(
                        p,
                        &mut vm,
                        &mut events,
                        &mut choices,
                        (destination, fight),
                        Some(6199),
                        &[(["s95", "s96"][fight], [19, 26][fight]), ("s97", 103)],
                    );
                    assert_eq!(vm.number("ark_regard"), before + f64::from(fight == 0));
                } else if destination == 6085 {
                    follow(
                        p,
                        &mut vm,
                        &mut events,
                        &mut choices,
                        (6085, 0),
                        None,
                        &[("s513", 14)],
                    );
                }
            }
            if vm.state.pending_choice == Some(6199) {
                // A second delay loses the fight. With flg2 set, take the
                // direct fight here to exercise the distinct s106/s200 return.
                let special = vm.number("flg2") > 0.0;
                let wait = !special && (evening + gate) % 2 == 1;
                if wait {
                    follow(
                        p,
                        &mut vm,
                        &mut events,
                        &mut choices,
                        (6199, 1),
                        Some(6213),
                        &[("s99", 14)],
                    );
                }
                if wait && memory == 1 {
                    follow(
                        p,
                        &mut vm,
                        &mut events,
                        &mut choices,
                        (6213, 1),
                        Some(6222),
                        &[("s100", 24), ("f100", 1)],
                    );
                    let answer = greeting % 2;
                    follow(
                        p,
                        &mut vm,
                        &mut events,
                        &mut choices,
                        (6222, answer),
                        None,
                        &[("s514", 22)][..1 - answer],
                    );
                } else {
                    follow(
                        p,
                        &mut vm,
                        &mut events,
                        &mut choices,
                        (if wait { 6213 } else { 6199 }, 0),
                        Some(6232),
                        &[("s101", 387)],
                    );
                    let tactic = (lunch + evening + gate) % 2;
                    let mut sequence = vec![(["s102", "s103"][tactic], 23), ("s104", 307)];
                    let next = if special {
                        sequence.extend([("s106", 198), ("s200", 70)]);
                        6402
                    } else {
                        sequence.extend([("s105", 58), ("s108", 169)]);
                        6321
                    };
                    follow(
                        p,
                        &mut vm,
                        &mut events,
                        &mut choices,
                        (6232, tactic),
                        Some(next),
                        &sequence,
                    );
                }
            }
            match vm.state.pending_choice {
                Some(6321) => {
                    follow(
                        p,
                        &mut vm,
                        &mut events,
                        &mut choices,
                        (6321, greeting),
                        Some(6339),
                        &[
                            (["s109", "s110", "s111"][greeting], [48, 55, 45][greeting]),
                            ("s112", 114),
                        ],
                    );
                    let plan = (memory + evening + first) % 3;
                    let before = vm.number("ark_regard");
                    // clear_hisui is an unlock flag, not a recorded ending.
                    // Only fixture 1 sets persistent.cleared explicitly.
                    assert_eq!(vm.gate("can_enter_cleared_branch"), gate == 1);
                    let wake = if gate == 1 { 6371 } else { 6363 };
                    follow(
                        p,
                        &mut vm,
                        &mut events,
                        &mut choices,
                        (6339, plan),
                        Some(wake),
                        &[
                            (["s113", "s114", "s115"][plan], [9, 22, 2][plan]),
                            ("s116", 35),
                            ("s116a", 15),
                        ],
                    );
                    assert_eq!(vm.number("ark_regard"), before + f64::from(plan == 0));
                    let Event::Choice(options) = vm.run(p).unwrap() else {
                        panic!("no wake menu")
                    };
                    assert_eq!(options.len(), if gate == 1 { 5 } else { 3 });
                }
                Some(6402) => {
                    follow(
                        p,
                        &mut vm,
                        &mut events,
                        &mut choices,
                        (6402, greeting),
                        Some(6420),
                        &[
                            (["s219", "s220", "s221"][greeting], [48, 55, 45][greeting]),
                            ("s222", 81),
                        ],
                    );
                    let ask = (gate + memory) % 2;
                    follow(
                        p,
                        &mut vm,
                        &mut events,
                        &mut choices,
                        (6420, ask),
                        Some(6434),
                        &[(["s223", "s224"][ask], [22, 26][ask]), ("s225", 33)],
                    );
                    assert_eq!(vm.number("flgC"), ask as f64);
                }
                _ => (),
            }
            if let Some(pc @ (6041 | 6073)) = vm.state.pending_choice {
                let answer = (greeting + gate) % 2;
                let lesson = if pc == 6041 { "s511" } else { "s512" };
                let rows = [(lesson, 17)];
                follow(
                    p,
                    &mut vm,
                    &mut events,
                    &mut choices,
                    (pc, answer),
                    None,
                    &rows[..1 - answer],
                );
            }
        }
        // Vary the alley decision across the independent test paths.
        if sleep && question == 1 {
            let before = vm.global.read.len();
            vm.choose(p, 1).unwrap();
            choices.push((5924, vm.state.pc));
            let answer = greeting % 2;
            let mut finished = false;
            for _ in 0..1000 {
                let event = vm.run(p).unwrap();
                events.push((
                    vm.state.pc,
                    vm.state.page.len(),
                    std::mem::discriminant(&event),
                ));
                match event {
                    Event::Choice(items) => {
                        assert_eq!((vm.state.pending_choice, items.len()), (Some(5943), 2));
                        assert!(vm.global.read.contains(&5941));
                        vm.choose(p, answer).unwrap();
                        choices.push((5943, vm.state.pc));
                    }
                    Event::End => {
                        assert!(vm.global.seen_labels.contains("endofplay"));
                        assert_eq!(vm.state.pc, 5577);
                        finished = true;
                        break;
                    }
                    _ => (),
                }
            }
            assert!(finished && vm.global.seen_labels.contains("s234"));
            assert_eq!(vm.global.seen_labels.contains("s532"), answer == 0);
            assert_eq!(
                vm.global.read.len(),
                before + 224 + 1 + if answer == 0 { 16 } else { 0 }
            );
        }
        if sleep && question == 0 {
            let before = vm.global.read.len();
            vm.choose(p, 0).unwrap();
            choices.push((5924, vm.state.pc));
            assert_eq!(vm.state.pc, 5925);
            let (alley, morning_scene, next, count) = if menu == 5842 {
                ("s217", "s235", 6098, 231 + 163)
            } else {
                ("s218", "s236", 6132, 377 + 299)
            };
            for _ in 0..2500 {
                let event = vm.run(p).unwrap();
                events.push((
                    vm.state.pc,
                    vm.state.page.len(),
                    std::mem::discriminant(&event),
                ));
                match event {
                    Event::Choice(items) => {
                        assert_eq!((vm.state.pending_choice, items.len()), (Some(next), 3));
                        break;
                    }
                    Event::Text(ref line) => {
                        assert!(!line.contains(['@', '|', '`']));
                        assert_eq!(vm.state.page.last(), Some(line));
                    }
                    Event::End => panic!("unexpected end at {} in {alley}", vm.state.pc),
                    _ => (),
                }
            }
            assert_eq!(vm.state.pending_choice, Some(next));
            assert!(vm.global.seen_labels.contains(alley));
            assert!(vm.global.seen_labels.contains(morning_scene));
            assert_eq!(vm.global.read.len(), before + count);
        }
        if sleep && question == 0 {
            let park = menu == 5842;
            let avoid = (evening + lunch + memory) % 2;
            if park {
                follow(
                    p,
                    &mut vm,
                    &mut events,
                    &mut choices,
                    (6098, greeting),
                    Some(6119),
                    &[
                        (["s237", "s238", "s239"][greeting], [20, 21, 22][greeting]),
                        ("s240", 17),
                    ],
                );
                follow(
                    p,
                    &mut vm,
                    &mut events,
                    &mut choices,
                    (6119, avoid),
                    Some(6132),
                    &[(["s241", "s242"][avoid], [147, 137][avoid])],
                );
                assert_eq!(vm.number("flgK"), avoid as f64);
            }
            let answer = (evening + memory) % 3;
            let mut expected = vec![(["s243", "s290", "s291"][answer], [16, 10, 6][answer])];
            let next = if park {
                expected.push(("s312", 512));
                if avoid == 1 {
                    expected.extend([("s314", 12), ("f314", 1)]);
                    6169
                } else {
                    expected.extend([("s312a", 183), ("s305", 244)]);
                    6256
                }
            } else {
                expected.push(("s313", 273));
                let kohaku = vm.number("kohaku_regard");
                expected.push(if vm.number("hisui_regard") >= kohaku {
                    ("s315", 79)
                } else {
                    ("s316", 218)
                });
                expected.push(("s306", 173));
                if kohaku >= 3.0 {
                    expected.push(("s317", 10));
                    6286
                } else {
                    6265
                }
            };
            follow(
                p,
                &mut vm,
                &mut events,
                &mut choices,
                (6132, answer),
                Some(next),
                &expected,
            );
            if next == 6256 && alternate {
                let before = vm.number("akiha_regard");
                follow(
                    p,
                    &mut vm,
                    &mut events,
                    &mut choices,
                    (6256, 1),
                    Some(6474),
                    &[
                        ("s317", 10),
                        ("s320", 100),
                        ("s321", 26),
                        ("s322", 141),
                        ("s325", 291),
                    ],
                );
                assert_eq!(vm.number("akiha_regard"), before + 1.0);
            } else if next == 6265 && alternate {
                follow(
                    p,
                    &mut vm,
                    &mut events,
                    &mut choices,
                    (6265, 1),
                    Some(6286),
                    &[("s317", 10)],
                );
            } else if next == 6256 {
                follow(
                    p,
                    &mut vm,
                    &mut events,
                    &mut choices,
                    (6256, 0),
                    Some(6272),
                    &[("s303", 415)],
                );
            } else if next == 6265 {
                follow(
                    p,
                    &mut vm,
                    &mut events,
                    &mut choices,
                    (6265, 0),
                    Some(6565),
                    &[("s414", 146), ("s386", 26)],
                );
            }
            if vm.state.pending_choice == Some(6286) {
                let help = usize::from(alternate);
                let prior = vm.number("hisui_regard");
                let kohaku = vm.number("kohaku_regard") > prior + help as f64 && gate == 2;
                let mut branch = vec![(["s318", "s319"][help], [94, 153][help]), ("s321", 26)];
                let dest = if kohaku {
                    branch.extend([("s324", 624), ("s416", 940)]);
                    7827
                } else {
                    branch.extend([("s323", 274), ("s386", 26)]);
                    6565
                };
                follow(
                    p,
                    &mut vm,
                    &mut events,
                    &mut choices,
                    (6286, help),
                    Some(dest),
                    &branch,
                );
                assert_eq!(
                    vm.number("hisui_regard"),
                    prior + help as f64 + f64::from(!kohaku)
                );
            }
            if vm.state.pending_choice == Some(6565) {
                follow(
                    p,
                    &mut vm,
                    &mut events,
                    &mut choices,
                    (6565, greeting),
                    Some(6781),
                    &[
                        (["s387", "s388", "s389"][greeting], [30, 24, 46][greeting]),
                        ("s390", 93),
                        ("s391", 85),
                    ],
                );
            }
            if let Some(topic @ (6474 | 6272)) = vm.state.pending_choice {
                follow(
                    p,
                    &mut vm,
                    &mut events,
                    &mut choices,
                    (topic, greeting),
                    Some(6493),
                    &[
                        (["s326", "s327", "s328"][greeting], [29, 21, 12][greeting]),
                        ("s329", 77),
                    ],
                );
                assert_eq!(vm.number("flgL"), f64::from(greeting == 0));
            }
            if vm.state.pending_choice == Some(6493) {
                // Path 9 earns one extra point here to test the 8/9 boundary later.
                let visit = if matches!(akiha_path, Some((9, _))) {
                    1
                } else {
                    (lunch + memory) % 2
                };
                let before = vm.number("akiha_regard");
                let meeting = if greeting == 0 {
                    ("s333", 23)
                } else {
                    ("s332", 54)
                };
                follow(
                    p,
                    &mut vm,
                    &mut events,
                    &mut choices,
                    (6493, visit),
                    Some(6517),
                    &[
                        (["s331", "s330"][visit], [99, 52][visit]),
                        meeting,
                        ("s334", 3),
                    ],
                );
                assert_eq!(vm.number("akiha_regard"), before + visit as f64);
            }
            if vm.state.pending_choice == Some(6781) {
                let greeting = if hisui_path.is_some() { 0 } else { greeting };
                if greeting == 2 {
                    follow(
                        p,
                        &mut vm,
                        &mut events,
                        &mut choices,
                        (6781, 1),
                        Some(6810),
                        &[("s393", 97), ("s396", 110), ("f396", 1)],
                    );
                } else {
                    follow(
                        p,
                        &mut vm,
                        &mut events,
                        &mut choices,
                        (6781, 0),
                        Some(6794),
                        &[("s392", 41), ("s394", 83)],
                    );
                    if greeting == 0 {
                        follow(
                            p,
                            &mut vm,
                            &mut events,
                            &mut choices,
                            (6794, 0),
                            Some(6801),
                            &[("s395", 145)],
                        );
                    } else {
                        follow(
                            p,
                            &mut vm,
                            &mut events,
                            &mut choices,
                            (6794, 1),
                            Some(6810),
                            &[("s396", 110), ("f396", 1)],
                        );
                    }
                }
                if vm.state.pending_choice == Some(6810) {
                    let answer = usize::from(greeting == 1);
                    follow(
                        p,
                        &mut vm,
                        &mut events,
                        &mut choices,
                        (6810, answer),
                        None,
                        &[("s528", 12)][..1 - answer],
                    );
                }
            }
            if next == 6169 {
                let accept = greeting % 2;
                follow(
                    p,
                    &mut vm,
                    &mut events,
                    &mut choices,
                    (6169, accept),
                    None,
                    &[("s533", 10)][..1 - accept],
                );
            }
        }
        if vm.state.pending_choice == Some(6434) {
            let wake = if gate == 1 { 6371 } else { 6363 };
            let ask = (gate + memory) % 2;
            let before = vm.number("ciel_regard");
            let plan = if ciel_path == Some(0) {
                0
            } else {
                greeting % 2
            };
            if ask == 0 {
                follow(
                    p,
                    &mut vm,
                    &mut events,
                    &mut choices,
                    (6434, 0),
                    Some(wake),
                    &[
                        ("s226", 65),
                        ("s228", 67),
                        ("s229", 8),
                        ("s233", 36),
                        ("s116a", 15),
                    ],
                );
            } else {
                follow(
                    p,
                    &mut vm,
                    &mut events,
                    &mut choices,
                    (6434, 1),
                    Some(6456),
                    &[("s227", 75), ("s228", 67), ("s230", 33)],
                );
                follow(
                    p,
                    &mut vm,
                    &mut events,
                    &mut choices,
                    (6456, plan),
                    Some(wake),
                    &[
                        (["s231", "s232"][plan], [15, 44][plan]),
                        ("s233", 36),
                        ("s116a", 15),
                    ],
                );
            }
            assert_eq!(vm.number("flgD"), ask as f64);
            assert_eq!(vm.number("flgE"), 1.0);
            assert_eq!(vm.number("ciel_regard"), before + (ask * plan) as f64);
        }
        if vm.state.pending_choice == Some(6517) {
            follow(
                p,
                &mut vm,
                &mut events,
                &mut choices,
                (6517, greeting),
                Some(6537),
                &[
                    (["s335", "s336", "s337"][greeting], [47, 54, 1][greeting]),
                    ("s338", 79),
                ],
            );
            assert_eq!(vm.number("flgN"), f64::from(greeting == 1));
            assert_eq!(vm.number("flgS"), f64::from(greeting == 2));
            let visit = usize::from(alternate);
            let scene = match (visit, greeting) {
                (0, 1) => ("s339", 42),
                (0, _) => ("s340", 74),
                (1, 2) => ("s341", 43),
                _ => ("s342", 43),
            };
            follow(
                p,
                &mut vm,
                &mut events,
                &mut choices,
                (6537, visit),
                Some(6733),
                &[scene, ("s343", 49)],
            );
            assert_eq!(vm.number("flgO"), f64::from(scene.0 == "s341"));
        }
        if vm.state.pending_choice == Some(6801) {
            let pick = usize::from(alternate);
            follow(
                p,
                &mut vm,
                &mut events,
                &mut choices,
                (6801, pick),
                Some(7024),
                &[(["s397", "s398"][pick], [103, 73][pick]), ("s399", 69)],
            );
        }
        if vm.state.pending_choice == Some(7827) {
            let pick = usize::from(alternate);
            follow(
                p,
                &mut vm,
                &mut events,
                &mut choices,
                (7827, pick),
                Some(7841),
                &[(["s417", "s418"][pick], [459, 299][pick]), ("s419", 632)],
            );
            assert_eq!(vm.number("flgR"), f64::from(pick == 0));
        }
        if vm.state.pending_choice == Some(6733) {
            let walk = greeting;
            let prior = vm.number("akiha_regard");
            follow(
                p,
                &mut vm,
                &mut events,
                &mut choices,
                (6733, walk),
                Some(6753),
                &[
                    (["s344", "s345", "s346"][walk], [86, 87, 30][walk]),
                    ("s347", 82),
                ],
            );
            let regard = prior + (2 - walk) as f64;
            assert_eq!(vm.number("akiha_regard"), regard);
            let answer = usize::from(alternate);
            follow(
                p,
                &mut vm,
                &mut events,
                &mut choices,
                (6753, answer),
                Some(6768),
                &[(["s348", "s349"][answer], [12, 11][answer]), ("s350", 25)],
            );
            assert_eq!(vm.number("akiha_regard"), regard + [1.0, -1.0][answer]);
        }
        if vm.state.pending_choice == Some(7024) {
            let pick =
                hisui_path.map_or(usize::from(alternate), |(path, _)| usize::from(path == 3));
            let prior = vm.number("hisui_regard");
            follow(
                p,
                &mut vm,
                &mut events,
                &mut choices,
                (7024, pick),
                Some(7038),
                &[(["s400", "s401"][pick], [42, 132][pick]), ("s402", 1813)],
            );
            assert_eq!(vm.number("hisui_regard"), prior + pick as f64);
            // This menu lists f404 before f403, opposite their script order.
            follow(
                p,
                &mut vm,
                &mut events,
                &mut choices,
                (7038, pick),
                Some(7756),
                &[(["s404", "s403"][pick], [220, 24][pick]), ("s405", 208)],
            );
        }
        if vm.state.pending_choice == Some(6768) {
            let help = usize::from(alternate);
            follow(
                p,
                &mut vm,
                &mut events,
                &mut choices,
                (6768, help),
                Some(6967),
                &[(["s351", "s352"][help], [204, 208][help]), ("s353", 64)],
            );
            let breakfast = greeting % 2;
            let apology = [6974, 6981][breakfast];
            follow(
                p,
                &mut vm,
                &mut events,
                &mut choices,
                (6967, breakfast),
                Some(apology),
                &[(["s354", "s355"][breakfast], [91, 71][breakfast])],
            );
            let reply = usize::from(alternate);
            let prior = vm.number("akiha_regard");
            let blocked = vm.number("flgO") >= 1.0;
            let mut expected = vec![(["s356", "s357"][reply], [49, 36][reply]), ("s358", 120)];
            if blocked {
                expected.extend([("s360", 160), ("f360", 1)]);
            }
            follow(
                p,
                &mut vm,
                &mut events,
                &mut choices,
                (apology, reply),
                Some(if blocked { 7011 } else { 6997 }),
                &expected,
            );
            assert_eq!(vm.number("akiha_regard"), prior + f64::from(reply == 0));
            if !blocked {
                let consult = greeting % 2;
                if consult == 0 {
                    follow(
                        p,
                        &mut vm,
                        &mut events,
                        &mut choices,
                        (6997, 0),
                        Some(7075),
                        &[("s359", 313), ("s361", 757)],
                    );
                } else {
                    follow(
                        p,
                        &mut vm,
                        &mut events,
                        &mut choices,
                        (6997, 1),
                        Some(7011),
                        &[("s360", 160), ("f360", 1)],
                    );
                }
            }
            if vm.state.pending_choice == Some(7011) {
                let skip = usize::from(alternate);
                follow(
                    p,
                    &mut vm,
                    &mut events,
                    &mut choices,
                    (7011, skip),
                    None,
                    &[("s534", 12)][..1 - skip],
                );
            }
        }
        // Reach every Akiha ending from start. The suffix varies actual choices,
        // never the score or current PC. Test both answers to the final lesson.
        if akiha_path.is_some() || vm.state.pending_choice == Some(7075) {
            let (path, skip) = akiha_path.unwrap_or((0, usize::from(alternate)));
            let cleared = vm.number("persistent.cleared");
            let mut step = |vm: &mut Vm, pc, pick, next, rows: &[(&str, usize)]| {
                follow(
                    p,
                    vm,
                    &mut events,
                    &mut choices,
                    (pc, pick),
                    Some(next),
                    rows,
                );
            };
            let (prompt, lesson, count) = 'ending: {
                if path == 0 {
                    step(&mut vm, 7075, 1, 7282, &[("s364", 91), ("f364", 1)]);
                    break 'ending (7282, "s535", 17);
                }
                step(&mut vm, 7075, 0, 7258, &[("s362", 512)]);
                if path == 1 {
                    step(&mut vm, 7258, 0, 7267, &[("s501", 95), ("f501", 1)]);
                    break 'ending (7267, "s536", 10);
                }
                step(&mut vm, 7258, 1, 7380, &[("s363", 229), ("s365", 479)]);
                let answer = match path {
                    2 | 5 | 9 => 0,
                    3 => 1,
                    4 => 3,
                    6..=8 => 2,
                    _ => unreachable!(),
                };
                let before = if path == 9 { 9.0 } else { 8.0 };
                assert_eq!(vm.number("akiha_regard"), before);
                step(
                    &mut vm,
                    7380,
                    answer,
                    7407,
                    &[
                        (
                            ["s366", "s367", "s368", "s369"][answer],
                            [12, 30, 8, 11][answer],
                        ),
                        ("s370", 160),
                    ],
                );
                let score = before + if answer == 2 { 1.0 } else { -1.0 };
                assert_eq!(vm.number("akiha_regard"), score);
                let fight = path % 2;
                step(
                    &mut vm,
                    7407,
                    fight,
                    7548,
                    &[
                        (["s371", "s372"][fight], [13, 18][fight]),
                        ("s373", 380),
                        ("s374", 1204),
                        ("s375", 601),
                    ],
                );
                if path == 2 {
                    step(&mut vm, 7548, 0, 7557, &[("s376", 50), ("f376", 1)]);
                    break 'ending (7557, "s537", 16);
                }
                step(&mut vm, 7548, 1, 7567, &[("s378", 52)]);
                if path == 3 {
                    step(&mut vm, 7567, 1, 7576, &[("s379", 61), ("f379", 1)]);
                    break 'ending (7576, "s538", 16);
                }
                step(&mut vm, 7567, 0, 7586, &[("s380", 181)]);
                if path == 4 {
                    step(&mut vm, 7586, 1, 7604, &[("s509", 141), ("f509", 1)]);
                    break 'ending (7604, "s539", 6);
                }
                assert_eq!(vm.number("akiha_regard"), score);
                if score < 9.0 {
                    step(
                        &mut vm,
                        7586,
                        0,
                        7616,
                        &[("s381", 56), ("s382", 69), ("f382", 1)],
                    );
                    break 'ending (7616, "s540", 9);
                }
                step(&mut vm, 7586, 0, 7595, &[("s381", 56)]);
                if path == 6 {
                    step(&mut vm, 7595, 0, 7616, &[("s382", 69), ("f382", 1)]);
                    break 'ending (7616, "s540", 9);
                }
                step(&mut vm, 7595, 1, 7626, &[("s383", 58)]);
                if path == 7 {
                    step(&mut vm, 7626, 0, 7653, &[("s385", 265), ("f385", 1)]);
                    (7653, "s541", 6)
                } else {
                    step(&mut vm, 7626, 1, 7638, &[("s384", 142), ("f384", 1)]);
                    (7638, "s542", 6)
                }
            };
            assert_eq!(
                vm.number("persistent.clear_akiha"),
                f64::from(matches!(path, 7 | 8))
            );
            assert_eq!(
                vm.number("persistent.clear_akiha_true"),
                f64::from(path == 7)
            );
            assert_eq!(
                vm.number("persistent.clear_akiha_good"),
                f64::from(path == 8)
            );
            assert_eq!(
                vm.number("persistent.cleared"),
                cleared + f64::from(matches!(path, 7 | 8))
            );
            follow(
                p,
                &mut vm,
                &mut events,
                &mut choices,
                (prompt, skip),
                None,
                &[(lesson, count)][..1 - skip],
            );
        }
        if hisui_path.is_some() || vm.state.pending_choice == Some(7756) {
            let (path, skip) = hisui_path.unwrap_or((0, usize::from(alternate)));
            let score = vm.number("hisui_regard");
            if hisui_path.is_some() {
                assert_eq!(score, [4.0, 5.0, 5.0, 6.0][path]);
            }
            let cleared = vm.number("persistent.cleared");
            let before = vm.number("persistent.clear_hisui");
            let unlocked = gate == 2;
            let pick = path % 2;
            let mut scenes = vec![(["s407", "s406"][pick], [41, 43][pick]), ("s408", 72)];
            let next = if score < 5.0 {
                scenes.extend([("s410", 17), ("f410", 1)]);
                7781
            } else {
                scenes.push(("s409", 1722));
                if unlocked {
                    7790
                } else {
                    scenes.extend([("s412", 678), ("f412", 1)]);
                    7802
                }
            };
            follow(
                p,
                &mut vm,
                &mut events,
                &mut choices,
                (7756, pick),
                Some(next),
                &scenes,
            );
            let good = next == 7790 && path == 3;
            if next == 7790 {
                follow(
                    p,
                    &mut vm,
                    &mut events,
                    &mut choices,
                    (7790, usize::from(good)),
                    Some(if good { 7817 } else { 7802 }),
                    if good {
                        &[("s413", 669), ("f413", 1)]
                    } else {
                        &[("s412", 678), ("f412", 1)]
                    },
                );
            }
            let won = score >= 5.0;
            assert_eq!(vm.number("persistent.clear_hisui"), before + f64::from(won));
            assert_eq!(vm.number("persistent.cleared"), cleared + f64::from(won));
            assert_eq!(
                vm.number("persistent.clear_hisui_true"),
                f64::from(won && !good)
            );
            assert_eq!(vm.number("persistent.clear_hisui_good"), f64::from(good));
            let (pc, lesson, count) = if !won {
                (7781, "s529", 18)
            } else if good {
                (7817, "s531", 12)
            } else {
                (7802, "s530", 7)
            };
            follow(
                p,
                &mut vm,
                &mut events,
                &mut choices,
                (pc, skip),
                None,
                &[(lesson, count)][..1 - skip],
            );
        }
        if matches!(ending, Some(Ending::Kohaku(..))) || vm.state.pending_choice == Some(7841) {
            let (path, skip) = match ending {
                Some(Ending::Kohaku(path, skip)) => (path, skip),
                _ => (0, usize::from(alternate)),
            };
            let outing = (path + skip) % 2;
            let visit = vm.number("flgR") == 1.0;
            let before = vm.number("persistent.cleared");
            follow(
                p,
                &mut vm,
                &mut events,
                &mut choices,
                (7841, outing),
                Some(7865),
                &[
                    (["s420", "s421"][outing], [173, 120][outing]),
                    ("s422", 1310),
                    (if visit { "s423" } else { "s424" }, 28),
                    ("s425", 1462),
                ],
            );
            assert_ne!(
                vm.global.seen_labels.contains("s423"),
                vm.global.seen_labels.contains("s424")
            );
            let (prompt, lesson, count) = if path == 0 {
                follow(
                    p,
                    &mut vm,
                    &mut events,
                    &mut choices,
                    (7865, 0),
                    Some(7874),
                    &[("s426", 102), ("f426", 1)],
                );
                (7874, "s543", 9)
            } else {
                follow(
                    p,
                    &mut vm,
                    &mut events,
                    &mut choices,
                    (7865, 1),
                    Some(7884),
                    &[("s427", 135)],
                );
                if path == 1 {
                    follow(
                        p,
                        &mut vm,
                        &mut events,
                        &mut choices,
                        (7884, 1),
                        Some(7893),
                        &[("s428", 70), ("f428", 1)],
                    );
                    (7893, "s544", 16)
                } else {
                    follow(
                        p,
                        &mut vm,
                        &mut events,
                        &mut choices,
                        (7884, 0),
                        Some(7908),
                        &[("s429", 390), ("f429", 1)],
                    );
                    (7908, "s545", 13)
                }
            };
            let won = f64::from(path == 2);
            assert_eq!(vm.number("persistent.clear_kohaku"), won);
            assert_eq!(vm.number("persistent.clear_kohaku_true"), won);
            assert_eq!(vm.number("persistent.cleared"), before + won);
            follow(
                p,
                &mut vm,
                &mut events,
                &mut choices,
                (prompt, skip),
                None,
                &[(lesson, count)][..1 - skip],
            );
        }
        if let Some(wake @ (6363 | 6371)) = vm.state.pending_choice {
            let width = if gate == 1 { 5 } else { 3 };
            assert_eq!(wake, if width == 5 { 6371 } else { 6363 });
            let pick = if matches!(ciel_path, Some(0..=2)) {
                0
            } else {
                (first + lunch + school + memory + evening) % width
            };
            let mut branch = vec![(
                ["s118", "s119", "s120", "s121", "s122"][pick],
                [250, 466, 545, 568, 577][pick],
            )];
            match pick {
                0 => branch.push(("s125", 120)),
                1 => branch.push(("s126", 131)),
                2 => branch.push(("s128", 145)),
                3 => (),
                4 => branch.push(("s127", 142)),
                _ => unreachable!(),
            }
            branch.push(("s129", 29));
            let stats = ["ark_regard", "ciel_regard", "akiha_regard"];
            let before = stats.map(|name| vm.number(name));
            follow(
                p,
                &mut vm,
                &mut events,
                &mut choices,
                (wake, pick),
                Some(6600),
                &branch,
            );
            for (index, name) in stats.iter().enumerate() {
                assert_eq!(
                    vm.number(name),
                    before[index] + if pick == index { 3.0 } else { 0.0 }
                );
            }
            assert_eq!(vm.number("flg4"), f64::from(pick == 0));
            assert_eq!(vm.number("flg5"), f64::from(pick == 1));
            let ask = (greeting + gate + memory) % 3;
            let ciel = vm.number("flgE") >= 1.0;
            follow(
                p,
                &mut vm,
                &mut events,
                &mut choices,
                (6600, ask),
                Some(if ciel { 6663 } else { 6628 }),
                &[
                    (["s130", "s131", "s132"][ask], [16, 22, 31][ask]),
                    if pick == 1 {
                        ("s134", 34)
                    } else {
                        ("s133", 11)
                    },
                    if ciel { ("s244", 25) } else { ("s135", 78) },
                ],
            );
            if ciel {
                let stay = if ciel_path == Some(2) {
                    1
                } else {
                    (lunch + memory + evening) % 2
                };
                let before = vm.number("ciel_regard");
                let meeting = vm.number("flg1") >= 1.0;
                let mut path = if stay == 0 {
                    vec![("s245", 19)]
                } else {
                    vec![
                        ("s246", 17),
                        if meeting { ("s248", 82) } else { ("s247", 16) },
                    ]
                };
                path.push(("s249", 2));
                follow(
                    p,
                    &mut vm,
                    &mut events,
                    &mut choices,
                    (6663, stay),
                    Some(6685),
                    &path,
                );
                assert_eq!(
                    vm.number("ciel_regard"),
                    before + f64::from(stay == 1 && meeting)
                );
            }
        }
        if vm.state.pending_choice == Some(6628) {
            let before = vm.number("ark_regard");
            let search = (first + evening + memory + school) % 2;
            let high = before >= 8.0 && search == 1;
            let dream = vm.number("flg4") >= 1.0;
            let mut branch = vec![
                match (search, high) {
                    (0, _) => ("s138", 55),
                    (_, true) => ("s137", 107),
                    _ => ("s136", 63),
                },
                ("s139", 49),
                if dream { ("s140", 75) } else { ("s141", 49) },
                ("s142", 469),
            ];
            if high {
                branch.push(("s143", 61));
            } else {
                branch.extend([
                    if search == 0 {
                        ("s144", 97)
                    } else {
                        ("s145", 98)
                    },
                    ("s149", 33),
                ]);
            }
            follow(
                p,
                &mut vm,
                &mut events,
                &mut choices,
                (6628, search),
                Some(if high { 6830 } else { 6854 }),
                &branch,
            );
            assert_eq!(vm.number("ark_regard"), before + f64::from(high));
            assert_eq!(vm.number("flg7"), f64::from(search == 0));
            assert_eq!(vm.number("flg8"), f64::from(search == 1 && !high));
            if high {
                let answer = (gate + lunch + evening) % 3;
                follow(
                    p,
                    &mut vm,
                    &mut events,
                    &mut choices,
                    (6830, answer),
                    Some(6854),
                    &[
                        (["s146", "s147", "s148"][answer], [86, 90, 88][answer]),
                        ("s149", 33),
                    ],
                );
            }
        }
        if vm.state.pending_choice == Some(6685) {
            let activity = (evening + gate + memory + first) % 3;
            let dream = vm.number("flg4") >= 1.0;
            follow(
                p,
                &mut vm,
                &mut events,
                &mut choices,
                (6685, activity),
                Some(6715),
                &[
                    (["s250", "s251", "s252"][activity], [4, 58, 17][activity]),
                    ("s253", 360),
                    if dream { ("s254", 37) } else { ("s255", 31) },
                    ("s256", 39),
                ],
            );
            assert_eq!(vm.number("flgI"), f64::from(activity == 1));
        }
        if vm.state.pending_choice == Some(6854) || matches!(ending, Some(Ending::Arc(..))) {
            // One explicit suffix per outcome; each runs through the real menus.
            let (path, skip) = match ending {
                Some(Ending::Arc(path, skip)) => (path, skip),
                _ => (0, (gate + memory) % 2),
            };
            let before = vm.number("persistent.cleared");
            let arc = vm.number("persistent.clear_ark");
            let replay = vm.number("persistent.ark_normalcleared");
            let mut step = |vm: &mut Vm, pc, pick, next, rows: &[(&str, usize)]| {
                follow(
                    p,
                    vm,
                    &mut events,
                    &mut choices,
                    (pc, pick),
                    Some(next),
                    rows,
                );
            };
            let (prompt, lesson, count) = 'ending: {
                let visit = path % 3;
                let mut score = vm.number("ark_regard");
                step(
                    &mut vm,
                    6854,
                    visit,
                    6873,
                    &[
                        (["s150", "s151", "s152"][visit], [86, 57, 22][visit]),
                        ("s153", 28),
                    ],
                );
                score += f64::from(visit == 0);
                assert_eq!(vm.number("ark_regard"), score);
                if path == 0 {
                    step(
                        &mut vm,
                        6873,
                        1,
                        6897,
                        &[("s155", 11), ("s156", 194), ("s158", 48), ("f158", 1)],
                    );
                    assert_eq!(vm.number("flg9"), 1.0);
                    break 'ending (6897, "s515", 13);
                }
                step(
                    &mut vm,
                    6873,
                    0,
                    7045,
                    &[("s154", 35), ("s156", 194), ("s157", 164), ("s159", 305)],
                );
                assert_eq!(vm.number("flg9"), 0.0);
                if path == 1 {
                    step(
                        &mut vm,
                        7045,
                        1,
                        7063,
                        &[("s161", 199), ("s107", 166), ("s107a", 103), ("f107a", 1)],
                    );
                    break 'ending (7063, "s516", 19);
                }
                step(&mut vm, 7045, 0, 7082, &[("s160", 33), ("s162", 87)]);
                if path == 2 {
                    step(
                        &mut vm,
                        7082,
                        1,
                        7063,
                        &[("s167", 41), ("s107a", 103), ("f107a", 1)],
                    );
                    break 'ending (7063, "s516", 19);
                }
                step(&mut vm, 7082, 0, 7089, &[("s163", 55)]);
                let topic = path % 3;
                step(
                    &mut vm,
                    7089,
                    topic,
                    7112,
                    &[
                        (["s164", "s165", "s166"][topic], [5, 13, 7][topic]),
                        ("s168", 5),
                    ],
                );
                score += [0.0, 1.0, -1.0][topic];
                assert_eq!(vm.number("ark_regard"), score);
                let snack = (path + skip) % 3;
                step(
                    &mut vm,
                    7112,
                    snack,
                    7132,
                    &[
                        (["s169", "s170", "s171"][snack], [66, 45, 84][snack]),
                        ("s172", 130),
                    ],
                );
                score += [2.0, -1.0, 0.0][snack];
                assert_eq!(vm.number("ark_regard"), score);
                let plan = (path + 2 * skip) % 3;
                let mut scenes = vec![
                    (["s173", "s174", "s175"][plan], [59, 43, 38][plan]),
                    ("s176", 279),
                ];
                if plan != 0 {
                    scenes.push(("s177", 68));
                }
                scenes.push(("s178", 182));
                step(&mut vm, 7132, plan, 7159, &scenes);
                assert_eq!(vm.number("flgA"), f64::from(plan == 0));
                if path == 3 {
                    follow(
                        p,
                        &mut vm,
                        &mut events,
                        &mut choices,
                        (7159, 0),
                        None,
                        &[("s179", 29), ("s510", 264)],
                    );
                    assert_eq!(vm.number("persistent.cleared"), before);
                    assert_eq!(vm.number("persistent.clear_ark"), arc);
                    return (events, choices, vm.global.read);
                }
                if path == 4 {
                    step(&mut vm, 7159, 2, 7183, &[("s500", 37), ("f500", 1)]);
                    break 'ending (7183, "s517", 12);
                }
                step(&mut vm, 7159, 1, 7174, &[("s180", 318)]);
                let detour = usize::from(path == 8);
                step(
                    &mut vm,
                    7174,
                    detour,
                    7292,
                    &[(["s181", "s182"][detour], [54, 171][detour]), ("s183", 87)],
                );
                assert_eq!(vm.number("flgB"), detour as f64);
                let mut menu = 7292;
                if path >= 6 {
                    step(&mut vm, menu, 1, 7299, &[("s184", 6)]);
                    menu = 7299;
                }
                if path >= 7 {
                    step(&mut vm, menu, 0, 7306, &[("s185", 3)]);
                    menu = 7306;
                }
                if path <= 7 {
                    step(
                        &mut vm,
                        menu,
                        usize::from(menu != 7292),
                        7315,
                        &[("s186", 138), ("f186", 1)],
                    );
                    break 'ending (7315, "s518", 9);
                }
                if detour == 1 {
                    step(
                        &mut vm,
                        7306,
                        0,
                        7332,
                        &[("s187", 246), ("s188", 21), ("f188", 1)],
                    );
                    break 'ending (7332, "s519", 20);
                }
                step(&mut vm, 7306, 0, 7342, &[("s187", 246), ("s189", 510)]);
                let decision = path - 9;
                step(
                    &mut vm,
                    7342,
                    decision,
                    7423,
                    &[
                        (["s190", "s191", "s192"][decision], [32, 8, 33][decision]),
                        ("s193", 1005),
                        ("s194", 89),
                    ],
                );
                score += 2.0 * f64::from(decision == 1);
                assert_eq!(vm.number("ark_regard"), score);
                let last = (decision + skip) % 3;
                let mut finale = vec![
                    (["s195", "s196", "s197"][last], [8, 5, 11][last]),
                    ("s198", 168),
                    ("s199", 1056),
                ];
                if replay == 0.0 {
                    finale.extend([("s52", 45), ("s52a", 169), ("f52a", 1)]);
                    step(&mut vm, 7423, last, 7685, &finale);
                } else {
                    finale.push(("s503", 45));
                    step(&mut vm, 7423, last, 7669, &finale);
                    if path == 11 {
                        step(&mut vm, 7669, 1, 7703, &[("s53a", 160), ("f53a", 1)]);
                        break 'ending (7703, "s521", 10);
                    }
                    step(&mut vm, 7669, 0, 7685, &[("s52a", 169), ("f52a", 1)]);
                }
                (7685, "s520", 7)
            };
            let won = f64::from(path >= 9);
            let normal = f64::from(path == 9 || path == 10);
            assert_eq!(vm.number("persistent.ark_normalcleared"), replay + normal);
            assert_eq!(vm.number("persistent.clear_ark"), arc + won);
            assert_eq!(vm.number("persistent.clear_ark_true"), normal);
            assert_eq!(
                vm.number("persistent.clear_ark_good"),
                f64::from(path == 11)
            );
            assert_eq!(vm.number("persistent.cleared"), before + won);
            follow(
                p,
                &mut vm,
                &mut events,
                &mut choices,
                (prompt, skip),
                None,
                &[(lesson, count)][..1 - skip],
            );
        }
        if vm.state.pending_choice == Some(6715) {
            let answer = (memory + evening + school) % 2;
            let before = vm.number("ciel_regard");
            follow(
                p,
                &mut vm,
                &mut events,
                &mut choices,
                (6715, answer),
                Some(6907),
                &[
                    (["s257", "s258"][answer], [42, 36][answer]),
                    ("s259", 400),
                    ("s260", 101),
                ],
            );
            let score = before + [-4.0, 3.0][answer];
            assert_eq!(vm.number("ciel_regard"), score);
            let earlier = vm.number("flgC") > 0.0;
            let tea = vm.number("flgI") > 0.0;
            let meeting = match (earlier, tea) {
                (false, false) => ("s263", 19),
                (true, true) => ("s264", 16),
                (false, true) => ("s265", 15),
                (true, false) => ("s266", 24),
            };
            let go = (lunch + evening + gate) % 2;
            follow(
                p,
                &mut vm,
                &mut events,
                &mut choices,
                (6907, go),
                Some(6946),
                &[(["s261", "s262"][go], [94, 58][go]), meeting, ("s267", 418)],
            );
            let ask = (memory + lunch + first) % 2;
            follow(
                p,
                &mut vm,
                &mut events,
                &mut choices,
                (6946, ask),
                Some(7200),
                &[
                    (["s268", "s269"][ask], [16, 7][ask]),
                    ("s270", 126),
                    ("s271", 548),
                    ("s273", 68),
                ],
            );
            let greeting = (memory + gate + evening) % 3;
            follow(
                p,
                &mut vm,
                &mut events,
                &mut choices,
                (7200, greeting),
                Some(7218),
                &[
                    (["s274", "s275", "s276"][greeting], [8, 4, 13][greeting]),
                    ("s277", 43),
                ],
            );
            let visit = if ciel_path.is_some() {
                1
            } else {
                (lunch + memory + school) % 2
            };
            if visit == 0 {
                follow(
                    p,
                    &mut vm,
                    &mut events,
                    &mut choices,
                    (7218, 0),
                    Some(7245),
                    &[("s278", 36), ("s282", 104), ("f282", 1)],
                );
            } else {
                follow(
                    p,
                    &mut vm,
                    &mut events,
                    &mut choices,
                    (7218, 1),
                    Some(7228),
                    &[("s279", 72)],
                );
                if ciel_path.is_none() {
                    let help = usize::from(score < 9.0);
                    follow(
                        p,
                        &mut vm,
                        &mut events,
                        &mut choices,
                        (7228, help),
                        Some(7245),
                        &[
                            (["s280", "s281"][help], [30, 106][help]),
                            ("s282", 104),
                            ("f282", 1),
                        ],
                    );
                }
            }
            if ciel_path.is_none() {
                let skip = (gate + evening) % 2;
                follow(
                    p,
                    &mut vm,
                    &mut events,
                    &mut choices,
                    (7245, skip),
                    None,
                    &[("s522", 13)][..1 - skip],
                );
            }
        }
        if let Some(Ending::Ciel(path, skip)) = ending {
            let mut step = |vm: &mut Vm, pc, pick, next, rows: &[(&str, usize)]| {
                follow(
                    p,
                    vm,
                    &mut events,
                    &mut choices,
                    (pc, pick),
                    Some(next),
                    rows,
                );
            };
            let score = vm.number("ciel_regard");
            assert_eq!(
                score,
                match path {
                    0 => 9.0,
                    1 => 10.0,
                    2 => 11.0,
                    _ => 13.0,
                }
            );
            let before = vm.number("persistent.cleared");
            step(
                &mut vm,
                7228,
                1,
                7364,
                &[("s281", 106), ("s283", 813), ("s284", 269)],
            );
            let (prompt, lesson, count) = 'ending: {
                let choice = (path + skip) % 2;
                let mut scenes = vec![
                    (["s285", "s286"][choice], [73, 25][choice]),
                    ("s287", 176),
                    ("s288", 110),
                ];
                if score < 11.0 {
                    scenes.extend([("s289", 289), ("s289a", 873), ("f289a", 1)]);
                    step(&mut vm, 7364, choice, 7455, &scenes);
                    break 'ending (7455, "s523", 13);
                }
                scenes.push(("s292", 60));
                step(&mut vm, 7364, choice, 7465, &scenes);
                let action = usize::from(path == 4);
                step(
                    &mut vm,
                    7465,
                    action,
                    7479,
                    &[(["s293", "s294"][action], [123, 214][action]), ("s295", 54)],
                );
                assert_eq!(vm.number("flgJ"), action as f64);
                if path == 2 {
                    step(
                        &mut vm,
                        7479,
                        0,
                        7455,
                        &[("s296", 20), ("s289a", 873), ("f289a", 1)],
                    );
                    break 'ending (7455, "s523", 13);
                }
                step(&mut vm, 7479, 1, 7489, &[("s297", 333)]);
                if path == 3 {
                    step(&mut vm, 7489, 1, 7498, &[("s298", 34), ("f298", 1)]);
                    break 'ending (7498, "s524", 16);
                }
                if path == 4 {
                    step(
                        &mut vm,
                        7489,
                        0,
                        7522,
                        &[("s299", 280), ("s300", 0), ("s301", 85), ("f301", 1)],
                    );
                    break 'ending (7522, "s525", 12);
                }
                step(&mut vm, 7489, 0, 7510, &[("s299", 280)]);
                if path == 5 {
                    step(&mut vm, 7510, 0, 7522, &[("s301", 85), ("f301", 1)]);
                    assert!(!vm.global.seen_labels.contains("s300"));
                    break 'ending (7522, "s525", 12);
                }
                step(&mut vm, 7510, 1, 7532, &[("s302", 600)]);
                let glasses = (path - 6) % 2;
                step(
                    &mut vm,
                    7532,
                    glasses,
                    7713,
                    &[
                        (["s504", "s505"][glasses], [772, 770][glasses]),
                        ("s307", 354),
                    ],
                );
                if path < 8 {
                    step(&mut vm, 7713, 0, 7725, &[("s308", 622), ("f308", 1)]);
                    (7725, "s526", 27)
                } else {
                    step(&mut vm, 7713, 1, 7740, &[("s310", 982), ("f310", 1)]);
                    (7740, "s527", 7)
                }
            };
            assert_eq!(
                vm.number("persistent.cleared"),
                before + f64::from(path >= 6)
            );
            assert_eq!(vm.number("persistent.clear_ciel"), f64::from(path >= 6));
            assert_eq!(
                vm.number("persistent.clear_ciel_good"),
                f64::from(path == 6 || path == 7)
            );
            assert_eq!(
                vm.number("persistent.clear_ciel_true"),
                f64::from(path >= 8)
            );
            follow(
                p,
                &mut vm,
                &mut events,
                &mut choices,
                (prompt, skip),
                None,
                &[(lesson, count)][..1 - skip],
            );
        }
        (events, choices, vm.global.read)
    };
    // Inject only the choice instruction, not a route unlock. Test every visible
    // selection through the real VM separately from the opening playthroughs.
    let branch_targets = |p: &Program| {
        let mut vm = Vm::new(p, "f20").unwrap();
        let mut targets = Vec::new();
        for (pc, ins) in p.ops.iter().enumerate() {
            let Op::Choice { items } = &ins.op else {
                continue;
            };
            for (index, item) in items.iter().enumerate() {
                vm.state.pc = pc;
                let Event::Choice(labels) = vm.run(p).unwrap() else {
                    panic!("expected choice at {pc}")
                };
                assert_eq!(labels.len(), items.len());
                assert_eq!(labels[index], item.caption);
                vm.choose(p, index).unwrap();
                assert_eq!(vm.state.pc, item.target);
                let Op::Jump { target } = p.ops[vm.state.pc].op else {
                    panic!("expected jump at {}", vm.state.pc)
                };
                assert!(matches!(p.ops[target].op, Op::Label { .. }));
                targets.push((pc, index, vm.state.pc, target));
            }
        }
        targets
    };
    // Exercise all classroom prompts at their own PCs. This covers both
    // answers without pretending the corresponding endings were unlocked.
    let lessons = |p: &Program, lang: &str| {
        use sha2::{Digest, Sha256};
        // Pin the three verified prompt strings without redistributing the script.
        let prompt_hash = match lang {
            "zh" => "0989d44e5d9ab6c02d4e7fbde12f068fb5ab37f1ca41c358b7f8c3ab06df1b15",
            "ja" => "628ee5de71a0b3c56cce9aa00afa2b7b10999ac2326132cab2773496c73b8118",
            "en" => "3ccccae4b049d73f4aa7b3bcae1370a3f6067db208201eb4fe359ec84950f5bd",
            _ => unreachable!(),
        };
        let mut visited = std::collections::BTreeSet::new();
        let mut traces = Vec::new();
        let mut classes = std::collections::BTreeSet::new();
        let mut vm = Vm::new(p, "f20").unwrap();
        for (pc, instruction) in p.ops.iter().enumerate() {
            let Op::Choice { items } = &instruction.op else {
                continue;
            };
            if items.len() != 2 || !matches!(p.ops[items[1].target].op, Op::Jump { target: 5565 }) {
                continue;
            }
            let Op::Jump { target } = p.ops[items[0].target].op else {
                unreachable!()
            };
            let Op::Call { target: entry } = p.ops[target + 1].op else {
                unreachable!()
            };
            let Op::Label { ref name } = p.ops[entry].op else {
                unreachable!()
            };
            if !name
                .strip_prefix('s')
                .and_then(|n| n.parse::<usize>().ok())
                .is_some_and(|n| (511..=545).contains(&n))
            {
                continue;
            }
            assert!(classes.insert(name.clone()));
            for answer in 0..2 {
                vm.state = Default::default();
                vm.global = Default::default();
                vm.history.clear();
                vm.global.vars.insert(
                    "persistent.ui_lang".into(),
                    blueglass_native::ir::Value::Text(lang.into()),
                );
                vm.state.pc = pc - 2;
                let Event::Text(prompt) = vm.run(p).unwrap() else {
                    panic!("missing prompt at {}", pc - 2)
                };
                assert_eq!(
                    format!("{:x}", Sha256::digest(prompt.as_bytes())),
                    prompt_hash
                );
                assert!(matches!(vm.run(p).unwrap(), Event::Choice(_)));
                assert_eq!(vm.state.pending_choice, Some(pc));
                vm.choose(p, answer).unwrap();
                let mut path = Vec::new();
                for _ in 0..500 {
                    let event = vm.run(p).unwrap();
                    if let Event::Text(line) = &event {
                        assert!(!line.contains(['@', '|', '`']));
                    }
                    path.push((
                        vm.state.pc,
                        vm.state.page.len(),
                        std::mem::discriminant(&event),
                    ));
                    if event == Event::End {
                        break;
                    }
                }
                assert_eq!(vm.state.pc, 5577);
                assert!(vm.state.ended && vm.global.seen_labels.contains("endofplay"));
                assert_eq!(vm.global.seen_labels.contains(name), answer == 0);
                assert_eq!(vm.global.read.len() > 1, answer == 0);
                visited.extend(vm.global.read.iter().copied());
                traces.push((pc, answer, path));
            }
        }
        assert_eq!(classes.len(), 35);
        assert_eq!(visited.len(), 494);
        (visited, traces)
    };
    // The selectable Good ending jumps to f53a, bypassing the alternate f53
    // prelude. Exercise the latter independently, not as a counted playthrough.
    let alternate_prelude = |p: &Program, key: &str| {
        let mut vm = Vm::new(p, "f53").unwrap();
        vm.global.vars.insert(
            "persistent.ui_lang".into(),
            blueglass_native::ir::Value::Text(key.into()),
        );
        let mut events = Vec::new();
        for _ in 0..1000 {
            let event = vm.run(p).unwrap();
            events.push((
                vm.state.pc,
                vm.state.page.len(),
                std::mem::discriminant(&event),
            ));
            if let Event::Choice(_) = event {
                break;
            }
            assert!(!matches!(event, Event::End));
        }
        assert_eq!(vm.state.pending_choice, Some(7703));
        assert!(vm.global.seen_labels.contains("s53") && vm.global.seen_labels.contains("s53a"));
        assert_eq!(vm.global.read.len(), 45 + 160 + 1);
        assert_eq!(vm.number("persistent.clear_ark_good"), 1.0);
        follow(
            p,
            &mut vm,
            &mut events,
            &mut vec![],
            (7703, 0),
            None,
            &[("s521", 10)],
        );
        (events, vm.global.read)
    };
    let alternate_good = alternate_prelude(&original, "zh");
    // These are separate entry points, not player routes unlocked by this test.
    let side_entries = |p: &Program, key: &str| {
        let mut visited = std::collections::BTreeSet::new();
        let mut traces = vec![];
        for (entry, rows, stop) in [("eclipse", 213, None), ("f415", 306 + 757, Some(7075))] {
            let mut vm = Vm::new(p, entry).unwrap();
            vm.global.vars.insert(
                "persistent.ui_lang".into(),
                blueglass_native::ir::Value::Text(key.into()),
            );
            let mut done = false;
            for _ in 0..5000 {
                let event = vm.run(p).unwrap();
                traces.push((
                    vm.state.pc,
                    vm.state.page.len(),
                    std::mem::discriminant(&event),
                ));
                match event {
                    Event::Text(line) => {
                        assert!(!line.contains(['@', '|', '`', '\\']) && !line.contains("!w"));
                        assert_eq!(vm.state.page.last(), Some(&line));
                    }
                    Event::Wait(seconds) if vm.state.pc == 97589 => assert_eq!(seconds, Some(2.0)),
                    Event::Choice(_) => {
                        assert_eq!(vm.state.pending_choice, stop);
                        done = true;
                        break;
                    }
                    Event::End => {
                        assert!(stop.is_none() && vm.state.ended);
                        done = true;
                        break;
                    }
                    _ => (),
                }
            }
            assert!(done);
            assert_eq!(vm.global.read.len(), rows, "{entry}");
            assert!(vm.global.seen_labels.contains(if stop.is_some() {
                "s415"
            } else {
                "eclipse"
            }));
            visited.extend(vm.global.read);
        }
        assert!(traces.iter().any(|(pc, _, _)| *pc == 97589));
        (visited, traces)
    };
    let side_baseline = side_entries(&original, "zh");
    let classroom = lessons(&original, "zh");
    let chinese_targets = branch_targets(&original);
    assert_eq!(chinese_targets.len(), 326);
    let mut paths = Vec::new();
    for first in 0..2 {
        for lunch in 0..3 {
            for school in 0..2 {
                for gate in 0..3 {
                    for memory in 0..=gate {
                        let route = (first, lunch, school, gate, memory);
                        for evening in 0..3 {
                            paths.push((route, evening, None, false, None));
                            if first == 0 && school == 0 && gate != 0 {
                                for pick in 0..2 {
                                    paths.push((route, evening, Some(pick), false, None));
                                    if pick == 1 && (lunch + gate + evening) % 2 == 0 {
                                        paths.push((route, evening, Some(pick), true, None));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    assert_eq!(paths.len(), 329);
    for ending in 0..10 {
        for skip in 0..2 {
            paths.push((
                (0, 0, 0, 2, 0),
                0,
                Some(1),
                false,
                Some(Ending::Akiha(ending, skip)),
            ));
        }
    }
    for (path, (lunch, gate, evening)) in [(0, 2, 2), (2, 1, 1), (1, 2, 1), (1, 2, 1)]
        .into_iter()
        .enumerate()
    {
        for skip in 0..2 {
            paths.push((
                (0, lunch, 0, gate, 1),
                evening,
                Some(1),
                true,
                Some(Ending::Hisui(path, skip)),
            ));
        }
    }
    for alternate in [false, true] {
        for path in 0..3 {
            for skip in 0..2 {
                paths.push((
                    (0, 0, 0, 2, 2),
                    2,
                    Some(1),
                    alternate,
                    Some(Ending::Kohaku(path, skip)),
                ));
            }
        }
    }
    for path in 0..12 {
        for skip in 0..2 {
            let gate = usize::from(path >= 10);
            paths.push((
                (0, 0, 0, gate, 0),
                1 - gate,
                None,
                false,
                Some(Ending::Arc(path, skip)),
            ));
        }
    }
    for path in 0..10 {
        for skip in 0..2 {
            paths.push((
                (1, 2, 1, 1, 0),
                2,
                None,
                false,
                Some(Ending::Ciel(path, skip)),
            ));
        }
    }
    assert_eq!(paths.len(), 413);
    let baseline: Vec<_> = paths
        .iter()
        .map(|&(route, evening, pick, alternate, ending)| {
            trace(&original, route, evening, pick, alternate, ending, "zh")
        })
        .collect();
    for (pc, width) in [
        (6363, 3),
        (6371, 5),
        (6600, 3),
        (6663, 2),
        (6628, 2),
        (6830, 3),
        (6685, 3),
        (6715, 2),
        (6907, 2),
        (6946, 2),
        (7200, 3),
        (7218, 2),
        (7228, 2),
        (7245, 2),
        (7364, 2),
        (7465, 2),
        (7479, 2),
        (7489, 2),
        (7510, 2),
        (7532, 2),
        (7713, 2),
        (6854, 3),
        (6873, 2),
        (7045, 2),
        (7082, 2),
        (7089, 3),
        (7112, 3),
        (7132, 3),
        (7159, 3),
        (7174, 2),
        (7292, 2),
        (7299, 2),
        (7306, 2),
        (7342, 3),
        (7423, 3),
        (7669, 2),
    ] {
        for pick in 0..width {
            assert!(
                baseline
                    .iter()
                    .any(|(_, choices, _)| choices.contains(&(pc, pc + 1 + 2 * pick))),
                "not reached from the opening: {pc}/{pick}"
            );
        }
    }
    let covered: std::collections::BTreeSet<_> = baseline
        .iter()
        .flat_map(|(_, _, read)| read.iter().copied())
        .chain(classroom.0.iter().copied())
        .chain(alternate_good.1.iter().copied())
        .chain(side_baseline.0.iter().copied())
        .collect();
    let missing: Vec<_> = original
        .ops
        .iter()
        .enumerate()
        .filter_map(|(pc, row)| {
            (matches!(row.op, Op::Text { .. }) && !covered.contains(&pc)).then_some(pc)
        })
        .collect();
    assert!(
        missing.is_empty(),
        "{} unvisited reviewed rows, first {:?}",
        missing.len(),
        missing.first()
    );
    for (language, key) in [(Language::English, "en"), (Language::Japanese, "ja")] {
        let mut catalogue = match &pack {
            Some(data) => Catalogue::load(&program, data, language),
            None => Catalogue::decode(
                &program,
                language,
                &serde_json::to_vec(&fixture[key]).unwrap(),
            ),
        }
        .unwrap();
        catalogue.swap(&mut program).unwrap();
        assert_eq!(program.source_id, original.source_id);
        let mut captions = 0;
        for (pc, (after, before)) in program.ops.iter().zip(&original.ops).enumerate() {
            match (&after.op, &before.op) {
                (Op::Text { .. }, Op::Text { .. }) => (),
                (Op::Choice { items }, Op::Choice { items: old }) => {
                    assert_eq!(items.len(), old.len());
                    for (new, base) in items.iter().zip(old) {
                        assert!(!new.caption.contains(['|', '@', '`']));
                        assert_eq!((new.target, &new.condition), (base.target, &base.condition));
                        captions += 1;
                    }
                }
                _ => assert_eq!(after.op, before.op, "non-text op changed at {pc}"),
            }
        }
        for pc in [61280, 61282] {
            assert!(matches!(program.ops[pc].op, Op::Wait { .. }));
        }
        // The question must precede the second wait, not slide into narration.
        for (pc, question) in [(61281, true), (61283, false)] {
            let Op::Text { text } = &program.ops[pc].op else {
                panic!("missing ending cue {pc}")
            };
            let spoken = if key == "en" {
                text.contains("?\"")
            } else {
                text.contains('「') && text.contains('」')
            };
            assert_eq!(spoken, question, "{key} ending at {pc}");
        }
        assert_eq!(captions, 326);
        assert_eq!(branch_targets(&program), chinese_targets);
        assert_eq!(lessons(&program, key), classroom);
        assert_eq!(alternate_prelude(&program, key), alternate_good);
        assert_eq!(side_entries(&program, key), side_baseline);
        for (i, &(route, evening, pick, alternate, ending)) in paths.iter().enumerate() {
            assert_eq!(
                trace(&program, route, evening, pick, alternate, ending, key),
                baseline[i],
                "{key}: {route:?} {evening} {pick:?} alt={alternate} ending={ending:?}"
            );
        }
        catalogue.swap(&mut program).unwrap();
        assert!(program
            .ops
            .iter()
            .zip(&original.ops)
            .all(|(a, b)| a.op == b.op));
    }
}
