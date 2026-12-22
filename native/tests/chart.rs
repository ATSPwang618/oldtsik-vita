#![cfg(feature = "media")]
mod support;
use blueglass_native::{
    app::App,
    ir::{Instruction, Op, Value},
    ui::{Input, Page},
    vm::{Audio, Vm},
};
use std::path::PathBuf;
fn selected(app: &App) -> &str {
    &app.chart.nodes[app.chart_selected().unwrap()].id
}
fn stub_target(app: &mut App, id: &str) {
    let node = app.chart.nodes[app.chart.index(id).unwrap()].clone();
    let pc = app.program.ops.len();
    app.program.labels.insert(node.branch_label.clone(), pc);
    for op in [
        Op::Label {
            name: node.branch_label,
        },
        Op::Text {
            text: "chart dispatch test".into(),
        },
        Op::Return,
    ] {
        app.program.ops.push(Instruction {
            file: "native-chart-fixture".into(),
            line: 1,
            op,
        });
    }
}
#[test]
fn chart_prologue_unlock_details_links_locate_and_dispatch_match_reference_rules() {
    std::env::set_var("SDL_VIDEODRIVER", "dummy");
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let root = std::env::var_os("BG_TEST_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    let saves = support::fresh_saves("chart");
    let mut app = App::new(root.join("local-data"), saves).unwrap();
    app.preferences.motion = false;
    app.vm.global.seen_labels.clear();
    app.vm
        .global
        .vars
        .insert("persistent.unlock_all_routes".into(), Value::Bool(false));
    app.ui.reset(Page::Chart);
    // The widened trailing edge must activate the same filter as its caption.
    app.chart_touch(530, 44).unwrap();
    assert_eq!(
        app.ui.tab, 9,
        "the expanded Eclipse / Classroom tab is clickable"
    );
    app.ui.tab = 0;
    app.chart_touch(546, 44).unwrap();
    assert_eq!(app.ui.tab, 0, "space past the tab does not activate it");
    let filter = &blueglass_native::chart::FILTERS[9];
    for label in [filter.chinese, filter.english] {
        assert!(
            app.media.width(label, 16, 0) <= 104,
            "{label} has room for padding"
        );
    }
    // Every filter uses the same breathing room, including the taller Eclipse card.
    for filter in 0..10 {
        app.ui.tab = filter;
        let mut rows = std::collections::BTreeMap::new();
        for (_, r) in app.chart_layout() {
            assert!(
                r.x >= 150 && r.y >= 120,
                "node leaves room for the inset row labels and header"
            );
            rows.entry(r.y)
                .and_modify(|bottom: &mut i32| *bottom = (*bottom).max(r.y + r.h))
                .or_insert(r.y + r.h);
        }
        for ((_, bottom), (next, _)) in rows.iter().zip(rows.iter().skip(1)) {
            assert_eq!(next - bottom, 16, "row gap in filter {filter}");
        }
    }
    app.ui.tab = 9;
    assert!(app.chart_select("ext_07"));
    let cards = app.chart_layout();
    let eclipse = cards
        .iter()
        .find(|(i, _)| Some(*i) == app.chart_selected())
        .unwrap()
        .1;
    let next = cards
        .iter()
        .filter(|(_, r)| r.y > eclipse.y)
        .min_by_key(|(_, r)| r.y)
        .unwrap()
        .1;
    assert_eq!((eclipse.w, eclipse.h), (164, 66));
    assert_eq!((next.w, next.h), (104, 56));
    // Pick an x shared by the Eclipse card and one classroom card.
    let next = cards
        .iter()
        .find(|(_, r)| r.y == next.y && r.x >= eclipse.x && r.x < eclipse.x + eclipse.w)
        .unwrap()
        .1;
    let scroll = app.chart_scroll(&cards).0;
    app.chart_touch(next.x + 10, eclipse.y + eclipse.h + 8 - scroll)
        .unwrap();
    assert_eq!(selected(&app), "ext_07", "tap in the new gap is inert");
    app.chart_touch(next.x + 10, next.y + 10 - scroll).unwrap();
    assert_ne!(
        selected(&app),
        "ext_07",
        "tap in the moved card still selects it"
    );
    app.ui.reset(Page::Chart);
    app.input(Input::Confirm).unwrap();
    assert_eq!(
        app.ui.page,
        Page::ChartDetail,
        "inspection is distinct from destructive jump"
    );
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.ui.page, Page::Confirm, "prologue always unlocked");
    app.input(Input::Back).unwrap();
    assert_eq!(app.ui.page, Page::ChartDetail);
    app.input(Input::Back).unwrap();
    assert!(app.chart_select("com_01"));
    app.input(Input::Confirm).unwrap();
    app.input(Input::Confirm).unwrap();
    assert_eq!(
        app.ui.page,
        Page::ChartDetail,
        "locked nodes remain inspectable, but cannot jump"
    );
    app.vm.global.seen_labels.insert("f21".into());
    app.input(Input::Confirm).unwrap();
    assert_eq!(
        app.ui.page,
        Page::Confirm,
        "branch label seen unlocks node even without s21"
    );
    app.input(Input::Back).unwrap();
    app.input(Input::Back).unwrap();
    app.vm = Vm::new(&app.program, "f21").unwrap();
    app.advance().unwrap();
    assert_eq!(
        app.vm.get("current_fc_node_id"),
        Value::Text("com_01".into())
    );
    app.ui.reset(Page::Chart);
    app.ui.tab = 9;
    app.input(Input::History).unwrap();
    assert_eq!(app.ui.tab, 0);
    assert_eq!(selected(&app), "com_01");
    app.input(Input::Left).unwrap();
    assert_eq!(selected(&app), "com_00");
    app.input(Input::Right).unwrap();
    assert_eq!(selected(&app), "com_01");
    app.chart_select("com_03");
    app.input(Input::Confirm).unwrap();
    app.input(Input::R).unwrap();
    app.input(Input::R).unwrap();
    app.ui.focus = 2; // second incoming edge: com_02 -> com_03
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.ui.page, Page::Chart);
    assert_eq!(selected(&app), "com_02");
    app.chart_select("ext_07");
    app.input(Input::Confirm).unwrap();
    app.input(Input::R).unwrap();
    app.input(Input::R).unwrap();
    for _ in 0..9 {
        app.input(Input::Down).unwrap();
    }
    assert_eq!(app.ui.focus, 9, "all nine ending links remain reachable");
    app.render().unwrap();
    app.input(Input::Confirm).unwrap();
    assert_eq!(selected(&app), "koh_06");
    app.chart_select("ext_07");
    let cards = app.chart_layout();
    assert_eq!(cards.len(), 54);
    let (scroll, max) = app.chart_scroll(&cards);
    assert!(scroll > 0 && max >= scroll);
    let bounds = cards
        .iter()
        .find(|(i, _)| *i == app.chart_selected().unwrap())
        .unwrap()
        .1;
    assert!(bounds.w >= 80 && bounds.y - scroll >= 103 && bounds.y - scroll + bounds.h <= 488);
    app.chart_touch(770, 120).unwrap();
    assert_eq!(app.ui.page, Page::ChartDetail);
    app.chart_touch(60, 40).unwrap();
    assert_eq!(app.ui.page, Page::Chart);
    // All original directed edges must be navigable in both directions via the detail list.
    for edge in app.chart.edges.clone() {
        for (from, to, outgoing) in [(&edge.from, &edge.to, true), (&edge.to, &edge.from, false)] {
            app.ui.reset(Page::Chart);
            assert!(app.chart_select(from));
            let index = app.chart_selected().unwrap();
            let incoming = app.chart.incoming(index);
            let links = if outgoing {
                app.chart.outgoing(index)
            } else {
                incoming.clone()
            };
            let target = app.chart.index(to).unwrap();
            let position = links.iter().position(|i| *i == target).unwrap();
            app.input(Input::Confirm).unwrap();
            app.input(Input::R).unwrap();
            app.input(Input::R).unwrap();
            app.ui.focus = 1 + position + if outgoing { incoming.len() } else { 0 };
            app.input(Input::Confirm).unwrap();
            assert_eq!(
                selected(&app),
                to,
                "edge {from}->{to} must remain navigable"
            );
        }
    }
    // Check every real detail in both languages against the handheld layout's actual font metrics.
    app.vm
        .global
        .vars
        .insert("persistent.unlock_all_routes".into(), Value::Bool(true));
    for english in [false, true] {
        app.preferences.english = english;
        for index in 0..app.chart.nodes.len() {
            let id = app.chart.nodes[index].id.clone();
            let fields = app.chart.fields(index, english);
            let wrap = |s: &str, w: i32, size: i32| {
                blueglass_native::text::wrap(s, w, |s| app.media.width(s, size, 0)).len()
            };
            assert!(
                wrap(fields.title, 588, 22) <= 2,
                "title clipped: {id} en={english}"
            );
            assert!(
                wrap(fields.desc, 588, 20) <= 6,
                "description clipped: {id} en={english}"
            );
            assert!(
                wrap(fields.branch, 868, 20) <= 4,
                "branch clipped: {id} en={english}"
            );
            assert!(
                wrap(
                    &format!("Cast: {}", app.chart.cast(index, english)),
                    868,
                    18
                ) <= 2,
                "cast clipped: {id} en={english}"
            );
            app.ui.reset(Page::Chart);
            app.chart_select(&id);
            app.render().unwrap();
            app.input(Input::Confirm).unwrap();
            app.render().unwrap();
            app.input(Input::R).unwrap();
            app.render().unwrap();
            app.input(Input::R).unwrap();
            app.render().unwrap();
        }
    }
    app.preferences.english = false;
    app.ui.reset(Page::Chart);
    // Capture/play a deterministic fixture using the real node's gate/preset/dispatch path.
    stub_target(&mut app, "ciel_03");
    app.vm
        .global
        .vars
        .insert("persistent.unlock_all_routes".into(), Value::Bool(true));
    app.vm.state.stack = vec![10, 20];
    app.vm.state.page = vec!["stale".into()];
    app.vm
        .state
        .vars
        .insert("ark_regard".into(), Value::Number(999.0));
    app.vm.state.audio = Audio::default();
    app.chart_select("ciel_03");
    app.input(Input::Confirm).unwrap();
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.ui.page, Page::Confirm);
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.ui.page, Page::Reading);
    assert!(app.vm.state.stack.is_empty());
    assert_eq!(app.vm.state.page, vec!["chart dispatch test"]);
    assert_eq!(app.vm.history.len(), 1);
    assert_eq!(app.vm.number("ark_regard"), 3.0);
    assert_eq!(app.vm.number("ciel_regard"), 11.0);
    assert_eq!(
        app.vm.get("current_fc_node_id"),
        Value::Text("ciel_03".into())
    );
    assert!(app.vm.get("persistent.unlock_all_routes").truth());
    assert!(!app.vm.get("_native_chart_scene").truth());
    app.input(Input::QuickSave).unwrap();
    let saved = blueglass_native::save::decode(
        &app.program,
        &std::fs::read(app.saves.join("quick.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        saved.chapter,
        app.vm.get("save_name").text(),
        "native save chapter should use the tracked chart caption, not raw script label"
    );

    app.vm
        .state
        .vars
        .insert("current_fc_node_id".into(), Value::Null);
    app.input(Input::QuickLoad).unwrap();
    app.input(Input::Confirm).unwrap();
    assert_eq!(
        app.vm.get("current_fc_node_id"),
        Value::Text("ciel_03".into())
    );
    // Scene-mode return must not resume an old call stack, stage or audio loop.
    stub_target(&mut app, "ext_01");
    app.ui.reset(Page::Chart);
    app.chart_select("ext_01");
    app.input(Input::Confirm).unwrap();
    app.input(Input::Confirm).unwrap();
    app.input(Input::Confirm).unwrap();
    assert!(app.vm.get("_native_chart_scene").truth());
    app.advance().unwrap();
    assert_eq!(app.ui.page, Page::Title);
    assert_eq!(app.vm.get("current_fc_node_id"), Value::Null);
    assert_eq!(app.vm.state.audio, Audio::default());
    // Master unlock never overrides missing imported labels.
    app.ui.reset(Page::Chart);
    app.chart_select("ciel_01");
    let index = app.chart_selected().unwrap();
    let missing = app.chart.nodes[index].seen_label.clone();
    app.program.labels.remove(&missing);
    app.input(Input::Confirm).unwrap();
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.ui.page, Page::ChartDetail);
    app.preferences.english = true;
    app.render().unwrap();
}
