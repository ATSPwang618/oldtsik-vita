#![cfg(feature = "test-input")]
use blueglass_native::{
    app::App,
    ir::{Expr, Instruction, Op, Value},
    ui::Page,
    vm::Vm,
};
use std::path::PathBuf;

#[test]
fn nvl_compositing_tracks_source_and_destination_pages() {
    std::env::set_var("SDL_VIDEODRIVER", "dummy");
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let root = std::env::var_os("BG_TEST_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
        .join("local-data");
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let saves = std::env::temp_dir().join(format!("blueglass-nvl-{}-{stamp}", std::process::id()));
    let mut app = App::new(root, saves).unwrap();
    app.program.labels = [("start".into(), 0)].into();
    app.preferences.opacity = 100;
    app.preferences.ctc = false;
    let plain = [255, 255, 255];
    let nvl = [105; 3];
    let wait = || Op::Wait { seconds: None };
    let text = || Op::Text {
        text: "NVL test letter".into(),
    };
    let shade = |color: &str, name: &str| Op::Command {
        name: "tsuki_solid".into(),
        args: [color, name]
            .into_iter()
            .map(|s| Expr::Literal {
                value: Value::Text(s.into()),
            })
            .collect(),
        kwargs: Default::default(),
    };
    let solid = |name| shade("#ffffff", name);
    app.program.ops = vec![
        solid("nowaitdisp"),
        text(),
        solid("crossfade_fst"),
        wait(),
        solid("lcartain_fst"),
        wait(),
        solid("nowaitdisp"),
        wait(),
        Op::ClearPage,
        solid("crossfade_fst"),
        wait(),
        text(),
        Op::ClearPage,
        solid("lcartain_fst"),
        wait(),
        text(),
        Op::ClearPage,
        solid("lcartain_fst"),
        wait(),
        text(),
        Op::ClearPage,
        solid("nowaitdisp"),
        wait(),
        text(),
        Op::ClearPage,
        solid("flash_black"),
        wait(),
        shade("#17222d", "nowaitdisp"),
        text(),
        solid("crossfade_fst"),
        wait(),
        shade("#17222d", "crossfade_fst"),
        wait(),
        Op::End,
    ]
    .into_iter()
    .enumerate()
    .map(|(i, op)| Instruction {
        file: "nvl-fixture.rpy".into(),
        line: i + 1,
        op,
    })
    .collect();
    app.vm = Vm::new(&app.program, "start").unwrap();
    app.ui.reset(Page::Reading);
    app.vm.state.stage.kind = "solid".into();
    check_inline_cursor(&mut app);
    check_previous_text_contrast(&mut app);
    check_reading_light(&mut app);
    app.preferences.opacity = 100;
    app.preferences.motion = true;
    app.vm = Vm::new(&app.program, "start").unwrap();
    let check = |app: &App, tag, old, new, composited| {
        assert_eq!(
            app.media.test_transition_rgb(false, 480, 100).unwrap(),
            old,
            "{tag}: outgoing target"
        );
        assert_eq!(
            app.media.test_transition_rgb(true, 480, 100).unwrap(),
            new,
            "{tag}: incoming target"
        );
        assert_eq!(
            app.media.test_output_rgb(480, 100).unwrap(),
            composited,
            "{tag}: final composited frame"
        );
    };
    app.advance().unwrap();
    app.reveal_text();
    app.advance().unwrap();
    check(&app, "retained dissolve", nvl, nvl, nvl);
    app.advance().unwrap();
    check(&app, "retained layered curtain", plain, plain, nvl);
    app.advance().unwrap();
    check(&app, "retained cut", plain, plain, nvl);
    app.advance().unwrap();
    check(&app, "clear with dissolve", nvl, plain, plain);
    app.advance().unwrap();
    app.reveal_text();
    app.advance().unwrap();
    check(&app, "clear with layered curtain", plain, plain, plain);
    app.preferences.aspect = 2;
    app.advance().unwrap();
    app.reveal_text();
    app.advance().unwrap();
    check(
        &app,
        "clear with full directional curtain",
        nvl,
        plain,
        plain,
    );
    app.advance().unwrap();
    app.reveal_text();
    app.advance().unwrap();
    check(&app, "clear with cut", plain, plain, plain);
    app.advance().unwrap();
    app.reveal_text();
    app.advance().unwrap();
    check(&app, "clear with flash", nvl, plain, plain);
    app.advance().unwrap();
    app.reveal_text();
    app.advance().unwrap();
    let dark = [23, 34, 45];
    check(&app, "dark to bright retained dissolve", dark, nvl, nvl);
    app.advance().unwrap();
    check(&app, "bright to dark retained dissolve", nvl, dark, dark);
    app.shutdown().unwrap();
}

fn check_reading_light(app: &mut App) {
    app.preferences.motion = false;
    let pixel = |app: &App, x, y| app.media.test_output_rgb(x, y).unwrap();
    app.vm.state.stage.name = "#ffffff".into();
    app.vm.state.page = vec!["one".into()];
    app.render_at(0).unwrap();
    let body = pixel(app, 480, 100);
    assert_eq!(pixel(app, 12, 100), body, "no left edge in the veil");
    assert_eq!(pixel(app, 948, 100), body, "no right edge in the veil");
    assert!(
        body[0] < 175 && body.iter().all(|&v| v == body[0]),
        "neutral, effective dimming: {body:?}"
    );
    let middle = pixel(app, 12, 390);
    let foot = pixel(app, 12, 530);
    assert!(
        middle[0] > body[0] && foot[0] > middle[0],
        "taper through the foot: {body:?}, {middle:?}, {foot:?}"
    );
    app.vm.state.page = vec!["another line\nanother line\nand another\nand another\nand another\nand another\nand another\nand another".into()];
    app.render_at(16).unwrap();
    for (x, y, expected) in [(480, 100, body), (12, 390, middle), (12, 530, foot)] {
        assert_eq!(
            pixel(app, x, y),
            expected,
            "the number of lines cannot change background light"
        );
    }
    app.vm.state.stage.name = "#17222d".into();
    app.render_at(32).unwrap();
    assert_eq!(
        pixel(app, 12, 100),
        [23, 34, 45],
        "dark stages retain their shadows"
    );
    app.vm.state.stage.name = "#b0b0b0".into();
    app.render_at(48).unwrap();
    let midtone = pixel(app, 12, 100)[0];
    assert!(
        176 - midtone < 255 - body[0] && midtone < 176,
        "midtone should receive less dimming than white"
    );
    app.preferences.opacity = 0;
    app.render_at(64).unwrap();
    assert_eq!(
        pixel(app, 12, 100),
        [176; 3],
        "zero opacity bypasses the grade"
    );

    // Exercise real decoded/cached art as well as the solid-color branch.
    app.vm.state.page = vec!["one".into()];
    app.vm.state.stage.kind = "bg".into();
    for aspect in 0..=2 {
        app.preferences.aspect = aspect;
        for (name, bright) in [("bg_51b", true), ("bg_01c", false)] {
            app.vm.state.stage.name = name.into();
            app.preferences.opacity = 0;
            app.render_at(80).unwrap();
            let bare = pixel(app, 480, 180);
            app.preferences.opacity = 100;
            app.render_at(96).unwrap();
            let grade = pixel(app, 480, 180);
            if bright {
                assert!(
                    bare[0] > 140 && grade[0] < bare[0] - 50,
                    "bright image {name} in aspect {aspect}: {bare:?} -> {grade:?}"
                );
            } else {
                assert_eq!(bare, grade, "keep night shadows in aspect {aspect}");
            }
        }
    }
    app.preferences.aspect = 0;
}

fn check_previous_text_contrast(app: &mut App) {
    app.vm.state.stage.name = "#000000".into();
    app.vm.state.page = vec!["HHH".into(), "HHH".into()];
    app.preferences.motion = false;
    let pitch = app.preferences.font_size + app.preferences.line_gap;
    let peak = |app: &App, top| {
        (top..top + app.preferences.font_size)
            .flat_map(|y| (142..196).map(move |x| app.media.test_output_rgb(x, y).unwrap()[2]))
            .max()
            .unwrap()
    };
    app.preferences.reading_contrast = true;
    app.render_at(0).unwrap();
    let active = peak(app, 72 + pitch);
    let previous = peak(app, 72);
    assert!(active > 230, "current passage stays fully bright: {active}");
    assert!(
        // The dim outline is composited beneath the glyph fill.
        previous.abs_diff(active / 2) <= 5,
        "earlier passage at 50%: {previous} / {active}"
    );
    app.preferences.reading_contrast = false;
    app.render_at(16).unwrap();
    assert_eq!(
        peak(app, 72),
        active,
        "contrast toggle still restores full brightness"
    );
    app.preferences.reading_contrast = true;
}

fn check_inline_cursor(app: &mut App) {
    app.preferences.opacity = 0;
    app.vm.state.stage.name = "#000000".into();
    app.vm.state.page = vec!["H".into()];
    let region = |app: &App, x0, y0, width, height| {
        (y0..y0 + height)
            .flat_map(|y| (x0..x0 + width).map(move |x| app.media.test_output_rgb(x, y).unwrap()))
            .collect::<Vec<_>>()
    };
    app.preferences.motion = false;
    app.render_at(0).unwrap();
    let inline = region(app, 167, 70, 34, 32);
    let footer = region(app, 720, 506, 118, 32);
    for x in [145, 625] {
        assert!(
            region(app, x, 512, 100, 22)
                .iter()
                .all(|&rgb| rgb == [0; 3]),
            "no permanent menu/page indicators in reading"
        );
    }
    app.preferences.ctc = true;
    app.render_at(0).unwrap();
    let cursor = region(app, 167, 70, 34, 32);
    assert!(cursor != inline, "a cursor follows the glyph");
    assert_eq!(region(app, 720, 506, 118, 32), footer, "no footer badge");
    app.render_at(330).unwrap();
    assert_eq!(
        region(app, 167, 70, 34, 32),
        cursor,
        "motion off keeps the cursor static"
    );
    app.preferences.motion = true;
    app.render_at(770).unwrap();
    assert_ne!(
        region(app, 167, 70, 34, 32),
        cursor,
        "motion on changes the cursor frame"
    );
    app.preferences.motion = false;
    app.vm.state.stage.phase = Some("left".into());
    app.render_at(790).unwrap();
    assert_eq!(
        region(app, 167, 70, 34, 32),
        inline,
        "phase cards suppress the cursor"
    );
    app.vm.state.stage.phase = None;
    app.preferences.ctc = false;
    app.preferences.opacity = 100;
}
