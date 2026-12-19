#![cfg(feature = "test-input")]
use blueglass_native::app::App;
use std::path::PathBuf;

#[test]
fn scroll_moves_the_stage_but_not_the_pillar_layers() {
    std::env::set_var("SDL_VIDEODRIVER", "dummy");
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let root = std::env::var_os("BG_TEST_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let saves =
        std::env::temp_dir().join(format!("blueglass-scroll-{}-{stamp}", std::process::id()));
    let mut app = App::new(root.join("local-data"), saves).unwrap();
    let red = [255, 0, 0];
    let blue = [0, 0, 255];
    let green = [0, 255, 0];
    let yellow = [255, 255, 0];
    let black = [0, 0, 0];
    app.media.transition_begin().unwrap();
    app.media.clear((0, 255, 0));
    app.media.rect(120, 2, 720, 540, (255, 0, 0, 255));
    app.media.transition_new();
    app.media.clear((255, 255, 0));
    app.media.rect(120, 2, 720, 540, (0, 0, 255, 255));
    // Horizontal PushMove still travels one full master width. Parts of the
    // master outside either 4:3 composition are empty, not pillar pixels.
    for (aspect, direction, progress, probes) in [
        (
            0,
            "lscroll_mid",
            0.50,
            vec![
                (20, 272, [237, 255, 0]),
                (300, 272, red),
                (480, 272, black),
                (660, 272, blue),
            ],
        ),
        (
            0,
            "rscroll_mid",
            0.50,
            vec![
                (930, 272, [237, 255, 0]),
                (300, 272, blue),
                (480, 272, black),
                (660, 272, red),
            ],
        ),
        (
            1,
            "tscroll_slw",
            0.50,
            vec![(20, 272, yellow), (480, 271, red), (480, 272, blue)],
        ),
        (
            1,
            "bscroll_mid",
            0.50,
            vec![(20, 272, [237, 255, 0]), (480, 271, blue), (480, 272, red)],
        ),
        (
            0,
            "lscroll_mid",
            0.00,
            vec![(20, 272, green), (480, 272, red)],
        ),
        (
            0,
            "rscroll_mid",
            1.00,
            vec![(20, 272, yellow), (480, 272, blue)],
        ),
        // Full-width scenes shift all pixels; fractional progress cannot open a black seam.
        (
            2,
            "lscroll_mid",
            0.50,
            vec![
                (20, 272, red),
                (479, 272, green),
                (480, 272, yellow),
                (930, 272, blue),
            ],
        ),
        (
            2,
            "rscroll_mid",
            0.50,
            vec![
                (20, 272, blue),
                (479, 272, yellow),
                (480, 272, green),
                (930, 272, red),
            ],
        ),
        (
            2,
            "tscroll_mid",
            0.50,
            vec![(100, 271, green), (100, 272, yellow)],
        ),
        (
            2,
            "bscroll_mid",
            0.50,
            vec![(100, 271, yellow), (100, 272, green)],
        ),
        (
            2,
            "rscroll_mid",
            0.349,
            vec![(334, 272, yellow), (335, 272, green)],
        ),
        (
            2,
            "rscroll_mid",
            0.3496,
            vec![(335, 272, yellow), (336, 272, green)],
        ),
        (
            2,
            "lscroll_mid",
            0.3496,
            vec![(623, 272, green), (624, 272, yellow)],
        ),
    ] {
        app.preferences.aspect = aspect;
        app.test_draw_transition_frame(direction, progress).unwrap();
        for (x, y, expected) in probes {
            let got = app.media.test_output_rgb(x, y).unwrap();
            assert!(
                got.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 2),
                "aspect={aspect}, {direction}, p={progress}, ({x},{y}): {got:?} != {expected:?}"
            );
        }
    }
    app.shutdown().unwrap();
}
