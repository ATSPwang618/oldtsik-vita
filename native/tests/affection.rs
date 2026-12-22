#![cfg(feature = "media")]
mod support;
use blueglass_native::{
    app::App,
    ir::Value,
    ui::{Input, Page},
};
use std::path::PathBuf;
#[test]
fn affection_has_controller_pages_and_preserves_return_focus() {
    std::env::set_var("SDL_VIDEODRIVER", "dummy");
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let root = std::env::var_os("BG_TEST_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    let mut app = App::new(root.join("local-data"), support::fresh_saves("affection")).unwrap();
    app.ui.reset(Page::Title);
    app.ui.open(Page::Extras);
    app.ui.focus = 3;
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.ui.page, Page::Affection);
    app.input(Input::R).unwrap();
    assert_eq!(
        app.ui.tab, 1,
        "ending overview must be reachable with shoulder input"
    );
    app.input(Input::Back).unwrap();
    assert_eq!((app.ui.page, app.ui.focus), (Page::Extras, 3));
    app.vm.global.seen_labels.clear();
    app.vm
        .global
        .vars
        .insert("persistent.unlock_all_routes".into(), Value::Bool(false));
    app.vm
        .state
        .vars
        .insert("ark_regard".into(), Value::Number(19.0));
    app.ui.open(Page::Affection);
    assert!(!app.affection_live());
    assert_eq!(app.affection_state(0).value, 0);
    app.ui.reset(Page::Reading);
    app.ui.open(Page::Pause);
    app.ui.focus = 5;
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.ui.page, Page::Affection);
    assert!(app.affection_live());
    assert_eq!(app.affection_state(0).value, 19);
    app.ui.focus = 2;
    app.input(Input::Confirm).unwrap();
    assert_eq!((app.ui.tab, app.ui.focus), (1, 4));
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.ui.page, Page::ChartDetail);
    assert_eq!(app.chart.nodes[app.chart_selected().unwrap()].id, "aki_08");
    app.input(Input::Confirm).unwrap();
    assert_eq!(
        app.ui.page,
        Page::ChartDetail,
        "viewing an ending must not bypass the chart lock"
    );
    app.input(Input::Back).unwrap();
    assert_eq!((app.ui.tab, app.ui.focus), (1, 4));
    app.input(Input::Up).unwrap();
    app.input(Input::Down).unwrap();
    assert_eq!(app.ui.focus, 4);
    app.input(Input::Back).unwrap();
    assert_eq!((app.ui.page, app.ui.focus), (Page::Pause, 5));
    app.input(Input::Back).unwrap();
    assert_eq!(app.ui.page, Page::Reading);
    app.ui.open(Page::Affection);
    app.affection_touch(650, 90).unwrap();
    assert_eq!(app.ui.tab, 1);
    for _ in 0..9 {
        app.input(Input::Down).unwrap();
    }
    assert_eq!(app.ui.focus, 9);
    app.render().unwrap();
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.chart.nodes[app.chart_selected().unwrap()].id, "ext_07");
    app.input(Input::Back).unwrap();
    assert_eq!((app.ui.page, app.ui.focus), (Page::Affection, 9));
    app.affection_touch(720, 520).unwrap();
    assert_eq!(app.ui.focus, 8);
    app.affection_touch(60, 135).unwrap();
    assert_eq!(app.ui.page, Page::ChartDetail);
    assert_eq!(app.chart.nodes[app.chart_selected().unwrap()].id, "ciel_07");
    app.input(Input::Back).unwrap();
    app.affection_touch(200, 90).unwrap();
    assert_eq!(app.ui.tab, 0);
    app.affection_touch(800, 145).unwrap();
    assert_eq!(app.ui.focus, 4);
    app.affection_touch(400, 335).unwrap();
    assert_eq!(app.ui.page, Page::ChartDetail);
    assert_eq!(app.chart.nodes[app.chart_selected().unwrap()].id, "koh_06");
    app.input(Input::Back).unwrap();
    assert_eq!((app.ui.tab, app.ui.focus), (1, 8));
    app.vm
        .global
        .vars
        .insert("persistent.clear_kohaku_true".into(), Value::Number(1.0));
    let before = app.vm.state.clone();
    let count = app.vm.cleared_count();
    for english in [false, true] {
        app.preferences.english = english;
        app.ui.tab = 0;
        for i in 0..5 {
            app.ui.focus = i;
            app.render().unwrap();
        }
        app.ui.tab = 1;
        for i in 0..10 {
            app.ui.focus = i;
            app.render().unwrap();
        }
    }
    assert_eq!(
        app.vm.state, before,
        "viewing progress pages must not change current run"
    );
    assert_eq!(app.vm.cleared_count(), count);
    // Native save/load restores local affection but must not roll back global ending discovery.
    app.ui.reset(Page::Reading);
    app.vm.state.page = vec!["profile save test".into()];
    app.vm
        .state
        .vars
        .insert("hisui_regard".into(), Value::Number(4.0));
    app.input(Input::QuickSave).unwrap();
    app.vm
        .state
        .vars
        .insert("hisui_regard".into(), Value::Number(0.0));
    app.vm.global.seen_labels.insert("s52a".into());
    app.input(Input::QuickLoad).unwrap();
    app.input(Input::Confirm).unwrap();
    app.ui.open(Page::Affection);
    assert_eq!(app.affection_state(3).value, 4);
    assert!(app.affection_state(3).warm);
    assert!(blueglass_native::affection::cleared(&app.vm, 0));
    // Main-menu profile masks live values even if a suspended run remains in memory.
    app.ui.reset(Page::Title);
    app.ui.open(Page::Extras);
    app.ui.open(Page::Affection);
    assert!(!app.affection_live());
    assert_eq!(app.affection_state(3).value, 0);
    app.render().unwrap();
    // Missing optional portraits must not break progress access; user gets an explicit fallback.
    let original_root = app.root.clone();
    let fallback = support::fresh_saves("profile-fallback");
    std::fs::create_dir_all(fallback.join("gui")).unwrap();
    std::fs::copy(
        original_root.join("gui/menu.png"),
        fallback.join("gui/menu.png"),
    )
    .unwrap();
    app.root = fallback;
    app.render().unwrap();
    app.root = original_root;
    // Both actual portrait expressions and both languages remain renderable for all five heroines.
    app.ui.reset(Page::Reading);
    app.ui.open(Page::Affection);
    app.vm.global.seen_labels.clear();
    app.vm.global.vars.clear();
    for english in [false, true] {
        app.preferences.english = english;
        for warm in [false, true] {
            for (i, hero) in blueglass_native::affection::HEROINES.iter().enumerate() {
                app.vm.state.vars.insert(
                    hero.variable.into(),
                    Value::Number(if warm {
                        hero.warm_threshold as f64
                    } else {
                        0.0
                    }),
                );
                app.ui.focus = i;
                assert_eq!(app.affection_state(i).warm, warm);
                app.render().unwrap();
                let path = app.root.join(format!(
                    "gui/portraits/{}_{}.png",
                    hero.key,
                    if warm { "warm" } else { "norm" }
                ));
                assert!(
                    path.is_file(),
                    "prepared portrait missing: {}",
                    path.display()
                );
            }
        }
    }
}
