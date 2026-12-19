use blueglass_native::{
    ir::{Op, Program},
    save, story_overlay,
    vm::{Event, Vm},
};
use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn local_prose_overlay_runs_with_same_pc_and_old_save_identity() {
    let data = std::env::var_os("BG_TEST_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
        .join("local-data");
    let original = Program::load(&data.join("story.json")).unwrap();
    let mut patched = original.clone();
    let applied = story_overlay::apply_local(&mut patched, &data).unwrap();
    assert!(applied.dialogue_count > 14000);
    assert!(applied.caption_count() > 50);
    let overlay: serde_json::Value =
        serde_json::from_slice(&std::fs::read(data.join("hawkwin-text.json")).unwrap()).unwrap();
    let entries = overlay["replacements"].as_array().unwrap();
    let selected: std::collections::BTreeSet<_> = entries
        .iter()
        .map(|e| e["pc"].as_u64().unwrap() as usize)
        .collect();
    assert_eq!(applied.dialogue_count, selected.len());
    assert_eq!(original.source_id, patched.source_id);
    assert_eq!(original.labels, patched.labels);
    assert_eq!(original.ops.len(), patched.ops.len());
    for (pc, (a, b)) in original.ops.iter().zip(&patched.ops).enumerate() {
        assert_eq!((&a.file, a.line), (&b.file, b.line));
        if selected.contains(&pc) {
            assert!(matches!((&a.op,&b.op),(Op::Text{text:x},Op::Text{text:y}) if x != y));
        } else {
            assert_eq!(
                serde_json::to_value(&a.op).unwrap(),
                serde_json::to_value(&b.op).unwrap()
            );
        }
    }
    let first=original.ops.iter().position(|e| matches!(&e.op,Op::Text{text} if text.contains("\u{6b63}\u{8eba}\u{5728}\u{533b}\u{9662}\u{7684}\u{75c5}\u{5e8a}"))).unwrap();
    let mut vm = Vm::new(&original, "start").unwrap();
    vm.state.pc = first;
    let old_text = vm.run(&original).unwrap();
    let buf = save::encode(&original, &vm.state, "test").unwrap();
    let state = save::decode(&patched, &buf).unwrap().state;
    assert_eq!(state, vm.state, "already-read saved text stays intact");
    vm.state.pc = first;
    let new_text = vm.run(&patched).unwrap();
    assert_ne!(old_text, new_text);
    assert!(
        matches!(new_text,Event::Text(ref text) if text.contains("\u{9192}\u{6765}\u{65f6}\u{53d1}\u{73b0}\u{81ea}\u{5df1}\u{8eba}"))
    );

    for e in overlay["choices"].as_array().unwrap() {
        let pc = e["pc"].as_u64().unwrap() as usize;
        let item = e["item"].as_u64().unwrap() as usize;
        assert_eq!(applied.caption(pc, item), e["after"].as_str());
        assert_eq!(
            original.ops[pc].op, patched.ops[pc].op,
            "captions must not change original choice identity"
        );
    }

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let tmp =
        std::env::temp_dir().join(format!("blueglass-hawkwin-{}-{stamp}", std::process::id()));
    std::fs::create_dir_all(&tmp).unwrap();
    let mut invalid = overlay;
    invalid["replacements"][0]["after"] = "{w}invalid".into();
    std::fs::write(
        tmp.join("hawkwin-text.json"),
        serde_json::to_vec(&invalid).unwrap(),
    )
    .unwrap();
    let mut unchanged = original.clone();
    assert!(story_overlay::apply_local(&mut unchanged, &tmp).is_err());
    assert_eq!(
        serde_json::to_vec(&original).unwrap(),
        serde_json::to_vec(&unchanged).unwrap()
    );
}

#[cfg(feature = "test-input")]
#[test]
fn app_displays_corrected_choice_and_restores_it_without_changing_the_selection_key() {
    use blueglass_native::{
        app::App,
        ui::{Input, Page},
    };
    std::env::set_var("SDL_VIDEODRIVER", "dummy");
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let root = std::env::var_os("BG_TEST_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
        .join("local-data");
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let saves =
        std::env::temp_dir().join(format!("blueglass-choice-{}-{stamp}", std::process::id()));
    let overlay: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.join("hawkwin-text.json")).unwrap()).unwrap();
    let entry = &overlay["choices"][0];
    let pc = entry["pc"].as_u64().unwrap() as usize;
    let index = entry["item"].as_u64().unwrap() as usize;
    let original = entry["before"].as_str().unwrap();
    let new = entry["after"].as_str().unwrap();
    assert_ne!(original, new);
    let mut app = App::new(root, saves).unwrap();
    app.ui.reset(Page::Reading);
    app.vm.state.pc = pc;
    app.advance().unwrap();
    let original_choices = app.vm.choices(&app.program).unwrap();
    let visible_index = original_choices
        .iter()
        .position(|(slot, _)| *slot == index)
        .unwrap();
    assert_eq!(original_choices[visible_index].1, original);
    assert_eq!(app.choices[visible_index], new);
    app.input(Input::QuickSave).unwrap();
    app.ui.reset(Page::Reading);
    app.input(Input::QuickLoad).unwrap();
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.choices[visible_index], new);
    let Op::Choice { items } = &app.program.ops[pc].op else {
        panic!("Expected choice")
    };
    let target = items[index].target;
    app.vm.choose(&app.program, visible_index).unwrap();
    assert_eq!(app.vm.state.pc, target);
    assert!(app.vm.global.chosen.contains(&format!("{pc}:{original}")));
    assert!(!app.vm.global.chosen.contains(&format!("{pc}:{new}")));
    app.shutdown().unwrap();
}
