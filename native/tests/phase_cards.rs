#![cfg(feature = "test-input")]
use blueglass_native::{
    app::App,
    ir::{Expr, Instruction, Op, Value},
    ui::{Input, Page},
    vm::{Event, Vm},
};
use std::{
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

// A flat 4x4 BMP is enough to observe layer opacity, placement, and draw order.
fn tile(root: &Path, path: &str, rgb: [u8; 3]) {
    let target = root.join(path);
    std::fs::create_dir_all(target.parent().unwrap()).unwrap();
    let mut bmp = vec![0u8; 102];
    bmp[..2].copy_from_slice(b"BM");
    for (offset, number) in [(2, 102u32), (10, 54), (14, 40), (18, 4), (22, 4), (34, 48)] {
        bmp[offset..offset + 4].copy_from_slice(&number.to_le_bytes());
    }
    bmp[26..30].copy_from_slice(&[1, 0, 24, 0]);
    for pixel in bmp[54..].as_chunks_mut::<3>().0 {
        pixel.copy_from_slice(&[rgb[2], rgb[1], rgb[0]]);
    }
    std::fs::write(target, bmp).unwrap();
}

fn assert_pixel(got: [u8; 3], expected: [u8; 3], tolerance: u8) {
    assert!(
        got.iter()
            .zip(expected)
            .all(|(actual, want)| actual.abs_diff(want) <= tolerance),
        "{got:?} != {expected:?}"
    );
}

#[test]
fn phase_layers_are_staged_and_badge_is_restored_mid_fade() {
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
    let fixture =
        std::env::temp_dir().join(format!("blueglass-phase-{}-{stamp}", std::process::id()));
    let data = fixture.join("data");
    let mut app = App::new(root.clone(), fixture.join("saves")).unwrap();
    tile(&data, "images/cg/base.png", [0, 0, 255]);
    tile(&data, "images/word/title.png", [255, 0, 0]);
    tile(&data, "images/word/day.png", [0, 255, 0]);
    tile(&data, "images/bg/fallback.png", [255, 255, 0]);
    std::fs::create_dir_all(data.join("gui/transitions")).unwrap();
    std::fs::copy(
        root.join("gui/transitions/bands-v1.bin"),
        data.join("gui/transitions/bands-v1.bin"),
    )
    .unwrap();
    app.root = data;
    app.preferences.aspect = 2;
    app.preferences.ctc = false;
    let lit = |value| Expr::Literal { value };
    let text = |s: &str| Value::Text(s.into());
    let cmd = |name: &str, args: Vec<Expr>| Op::Command {
        name: name.into(),
        args,
        kwargs: Default::default(),
    };
    let wait = |seconds| Op::Wait {
        seconds: Some(lit(Value::Number(seconds))),
    };
    app.program.labels = [("start".into(), 0)].into();
    app.program.defaults = [
        ("phase_bg".into(), text("base")),
        ("phase_bg_kind".into(), text("cg")),
        ("phase_title_a".into(), text("title")),
        ("phase_title_b".into(), text("day")),
    ]
    .into();
    app.program.ops = vec![
        Op::Text {
            text: "Old page".into(),
        },
        Op::ClearPage,
        cmd("native_phase_show", vec![lit(text("left"))]),
        wait(2.2),
        cmd("native_phase_hide", vec![]),
        cmd(
            "tsuki_solid",
            vec![lit(text("#000000")), lit(text("crossfade_fst"))],
        ),
        wait(0.35),
        Op::Set {
            name: "phase_bg".into(),
            value: lit(text("fallback")),
        },
        Op::Set {
            name: "phase_title_a".into(),
            value: lit(text("missing")),
        },
        Op::Set {
            name: "phase_title_b".into(),
            value: lit(text("")),
        },
        cmd("native_phase_show", vec![lit(text("right"))]),
        wait(2.2),
        Op::End,
    ]
    .into_iter()
    .enumerate()
    .map(|(i, op)| Instruction {
        file: "phase-fixture.rpy".into(),
        line: i + 1,
        op,
    })
    .collect();
    app.vm = Vm::new(&app.program, "start").unwrap();
    app.ui.reset(Page::Reading);
    app.advance().unwrap();
    app.advance().unwrap();
    assert!(matches!(app.wait, Some(Event::Wait(Some(2.2)))));
    assert!(app.vm.state.page.is_empty());
    // The second curtain's outgoing target is base only. Its incoming target
    // contains calligraphy but not the day badge.
    assert_eq!(
        app.media.test_transition_rgb(false, 100, 300).unwrap(),
        [0, 0, 255]
    );
    assert_eq!(
        app.media.test_transition_rgb(true, 100, 300).unwrap(),
        [255, 0, 0]
    );
    assert_eq!(
        app.media.test_transition_rgb(true, 100, 70).unwrap(),
        [0, 0, 255]
    );
    assert!(app.vm.global.seen_cgs.contains("base"));
    app.next_at = app.media.ticks() + 1925;
    app.render().unwrap();
    assert_pixel(
        app.media.test_output_rgb(100, 70).unwrap(),
        [0, 180, 75],
        10,
    );
    app.input(Input::QuickSave).unwrap();
    app.next_at = app.media.ticks() + 1000;
    app.render().unwrap();
    assert_pixel(app.media.test_output_rgb(100, 70).unwrap(), [0, 255, 0], 1);
    app.input(Input::QuickLoad).unwrap();
    app.input(Input::Confirm).unwrap();
    app.render().unwrap();
    assert_pixel(
        app.media.test_output_rgb(100, 70).unwrap(),
        [0, 180, 75],
        22,
    );
    app.input(Input::Confirm).unwrap();
    assert!(matches!(app.wait, Some(Event::Wait(Some(0.35)))));
    assert_pixel(
        app.media.test_transition_rgb(false, 100, 70).unwrap(),
        [0, 180, 75],
        22,
    );
    assert_eq!(
        app.media.test_transition_rgb(true, 100, 70).unwrap(),
        [0, 0, 0]
    );
    app.preferences.motion = false;
    app.advance().unwrap();
    assert_eq!(app.vm.state.stage.kind, "bg");
    assert_eq!(app.vm.state.stage.name, "fallback");
    app.render().unwrap();
    assert_eq!(app.media.test_output_rgb(650, 70).unwrap(), [255, 255, 0]);
    app.shutdown().unwrap();
}
