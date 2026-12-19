use blueglass_native::{
    ir::Program,
    vm::{Event, Vm},
};
#[test]
fn every_real_label_runs_to_an_interaction_or_return() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("local-data/story.json");
    let p = Program::load(&path)
        .expect("This integration test requires a locally prepared native/local-data/story.json");
    let mut failures = Vec::new();
    let mut text_count = 0;
    for label in p.labels.keys() {
        let mut vm = Vm::new(&p, label).unwrap();
        for _ in 0..1000 {
            match vm.run(&p) {
                Ok(Event::Text(_)) => {
                    text_count += 1;
                    break;
                }
                Ok(Event::Choice(_) | Event::End) => break,
                Ok(_) => {}
                Err(e) => {
                    failures.push(format!("{label}: {e}"));
                    break;
                }
            }
        }
    }
    assert!(
        text_count > 800,
        "Unexpectedly few executable text labels: {text_count}"
    );
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
#[test]
fn deterministic_first_choice_playthrough_save_and_restore() {
    let p = Program::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("local-data/story.json"),
    )
    .unwrap();
    let mut vm = Vm::new(&p, "start").unwrap();
    let (mut texts, mut choices, mut stages) = (0, 0, 0);
    for _ in 0..12000 {
        match vm.run(&p).unwrap() {
            Event::Text(_) => texts += 1,
            Event::Choice(_) => {
                choices += 1;
                vm.choose(&p, 0).unwrap()
            }
            Event::Stage | Event::Phase => stages += 1,
            Event::End => break,
            _ => {}
        }
        if texts == 150 {
            let bytes = blueglass_native::save::encode(&p, &vm.state, "integration").unwrap();
            let restored = blueglass_native::save::decode(&p, &bytes).unwrap();
            assert_eq!(restored.state, vm.state);
        }
        if texts > 1000 && choices > 2 {
            break;
        }
    }
    assert!(
        texts > 1000 && choices > 2 && stages > 50,
        "texts={texts},choices={choices},stages={stages}"
    );
    println!("Real-script sample: {texts} texts, {choices} choices, {stages} scene events; not full-route validation");
}
