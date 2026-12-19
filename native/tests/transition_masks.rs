#![cfg(feature = "test-input")]
use blueglass_native::app::App;
use std::path::PathBuf;

#[test]
fn directional_masks_match_reference_profile_samples() {
    std::env::set_var("SDL_VIDEODRIVER", "dummy");
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let root = std::env::var_os("BG_TEST_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let saves = std::env::temp_dir().join(format!("blueglass-mask-{}-{stamp}", std::process::id()));
    let mut app = App::new(root.join("local-data"), saves).unwrap();
    assert!(!app.preferences.classic_wipes);
    app.media.transition_begin().unwrap();
    app.media.clear((0, 0, 0));
    app.media.transition_new();
    app.media.clear((255, 255, 255));
    for (name, horizontal, reverse) in [
        ("lshutter_fst", true, false),
        ("rshutter_fst", true, true),
        ("tcartain_fst", false, false),
        ("bcartain_fst", false, true),
    ] {
        let pixel = |app: &App, i| {
            if horizontal {
                app.media.test_output_rgb(i, 272).unwrap()[0]
            } else {
                app.media.test_output_rgb(480, i).unwrap()[0]
            }
        };
        app.preferences.aspect = 2;
        app.test_draw_transition_frame(name, 0.5).unwrap();
        let extent = if horizontal { 960 } else { 544 };
        let samples: Vec<_> = (0..extent).step_by(12).map(|i| pixel(&app, i)).collect();
        assert!(
            samples
                .windows(2)
                .all(|p| if reverse { p[0] <= p[1] } else { p[0] >= p[1] }),
            "single sweep: {name}: {samples:?}"
        );
        assert!(
            samples.iter().any(|p| (35..220).contains(p)),
            "feathered boundary: {name}"
        );
        app.test_draw_transition_frame(name, 0.).unwrap();
        assert_eq!(pixel(&app, 12), 0);
        app.test_draw_transition_frame(name, 1.).unwrap();
        assert_eq!(pixel(&app, extent - 12), 255);
    }
    app.preferences.classic_wipes = true;
    // Samples calculated from the original PNG red channel and Ren'Py's 8-step
    // ramp; include soft boundary pixels to reject old hard-edge rectangles.
    for (aspect, transition, x, y, p, gray) in [
        (0, "lshutter_fst", 126, 272, 0.37, 202u8),
        (0, "rshutter_fst", 131, 272, 0.37, 202),
        (0, "tshutter_fst", 480, 8, 0.37, 202),
        (0, "bshutter_fst", 480, 13, 0.37, 202),
        (2, "lshutter_fst", 7, 272, 0.37, 74),
        (2, "rshutter_fst", 12, 272, 0.37, 74),
        (2, "tshutter_fst", 480, 45, 0.50, 53),
        (2, "bshutter_fst", 480, 45, 0.50, 202),
        (0, "lcartain_fst", 335, 272, 0.50, 207),
        (0, "rcartain_fst", 335, 272, 0.50, 48),
        (0, "tcartain_fst", 480, 163, 0.50, 207),
        (0, "bcartain_fst", 480, 163, 0.50, 48),
        (2, "lcartain_fst", 287, 272, 0.50, 175),
        (2, "rcartain_fst", 287, 272, 0.50, 80),
        (2, "tcartain_fst", 480, 179, 0.50, 216),
        (2, "bcartain_fst", 480, 179, 0.50, 39),
        // 4:3 side panels dissolve over min(duration, 0.35), regardless of mask direction.
        (0, "lcartain_fst", 20, 272, 0.50, 146),
        (1, "bcartain_fst", 939, 272, 0.50, 146),
        (0, "lcartain_slw", 20, 272, 0.50, 255),
        (0, "lcartain_slw", 480, 272, 0.00, 0),
        (0, "lcartain_slw", 480, 272, 1.00, 255),
    ] {
        app.preferences.aspect = aspect;
        app.test_draw_transition_frame(transition, p).unwrap();
        let pixel = app.media.test_output_rgb(x, y).unwrap();
        assert!(
            pixel.into_iter().all(|c| c.abs_diff(gray) <= 2),
            "{transition} aspect {aspect} at ({x},{y}) p={p}: got {pixel:?}, expected {gray}"
        );
    }
    app.shutdown().unwrap();
}
