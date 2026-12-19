#![cfg(all(feature = "media", feature = "test-input"))]
mod support;
use blueglass_native::{
    app::App,
    ui::{Input, Page},
};
use std::path::PathBuf;

#[test]
fn fusion_surfaces_do_not_change_navigation_or_leak_onto_classic_screens() {
    std::env::set_var("SDL_VIDEODRIVER", "dummy");
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let root = std::env::var_os("BG_TEST_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    let mut app = App::new(root.join("local-data"), support::fresh_saves("fusion")).unwrap();
    app.preferences.motion = false;
    app.render_at(100).unwrap();
    let title_pixel = app.media.test_output_rgb(480, 534).unwrap();
    let palette_samples = [
        (Page::Save, (509, 176)),
        (Page::Load, (509, 176)),
        (Page::Gallery, (568, 294)),
        (Page::Music, (917, 310)),
        (Page::Chart, (935, 330)),
        (Page::Settings, (70, 300)),
        (Page::Pause, (420, 148)),
        (Page::Extras, (840, 160)),
        (Page::History, (840, 110)),
        (Page::Help, (840, 160)),
        (Page::About, (840, 160)),
        (Page::Affection, (325, 380)),
        (Page::Data, (892, 400)),
    ];
    for (page, (x, y)) in palette_samples {
        app.ui.reset(page);
        app.render_at(120).unwrap();
        let panel = app.media.test_output_rgb(x, y).unwrap();
        assert_eq!(panel, [19, 41, 68], "{page:?} uses the shared panel");
        let bar = app.media.test_output_rgb(580, 535).unwrap();
        assert_eq!(
            bar,
            [232, 241, 252],
            "{page:?} uses the shared single footer"
        );
    }
    app.ui.reset(Page::Gallery);
    app.input(Input::Right).unwrap();
    assert_eq!(app.ui.focus, 1);
    app.ui.reset(Page::Settings);
    app.input(Input::R).unwrap();
    assert_eq!(app.ui.tab, 1);
    app.ui.reset(Page::Title);
    let r = blueglass_native::ui::title_rect(0);
    assert_eq!((r.x, r.y, r.w, r.h), (198, 412, 139, 34));
    app.render_at(140).unwrap();
    assert_eq!(app.media.test_output_rgb(480, 534).unwrap(), title_pixel);
    // Moving focus must recolor only the glyphs, not the sky beside them.
    let side = (r.x + 9, r.y + 16);
    let selected_side = app.media.test_output_rgb(side.0, side.1).unwrap();
    let glyph_pixels = |app: &App| {
        (r.y + 6..r.y + 30)
            .flat_map(|y| (r.x + 24..r.x + r.w - 24).map(move |x| (x, y)))
            .map(|(x, y)| app.media.test_output_rgb(x, y).unwrap())
            .collect::<Vec<_>>()
    };
    let selected_glyphs = glyph_pixels(&app);
    app.input(Input::Right).unwrap();
    assert_eq!(app.ui.focus, 1);
    app.render_at(150).unwrap();
    assert_eq!(
        selected_side,
        app.media.test_output_rgb(side.0, side.1).unwrap(),
        "title focus must not draw a panel around the label"
    );
    let idle_glyphs = glyph_pixels(&app);
    assert!(
        selected_glyphs
            .iter()
            .zip(idle_glyphs)
            .any(|(bright, idle)| {
                bright[0] > 220 && bright[1] > 200 && idle[0] < 80 && idle[1] < 100
            }),
        "title focus makes the existing dark glyphs visibly brighter"
    );
    app.ui.focus = 0;
    let tap = |app: &mut App, x, y| {
        app.media.inject_tap(x, y);
        for _ in 0..16 {
            app.poll().unwrap();
        }
    };
    let settings = blueglass_native::ui::title_rect(6);
    let hover = |app: &mut App, x, y| {
        app.media.inject_hover(x, y);
        for _ in 0..16 {
            app.poll().unwrap();
        }
    };
    hover(
        &mut app,
        settings.x + settings.w / 2,
        settings.y + settings.h / 2,
    );
    assert_eq!((app.ui.page, app.ui.focus), (Page::Title, 6));
    hover(&mut app, 20, 20);
    assert_eq!(app.ui.focus, 6);
    app.input(Input::Left).unwrap();
    assert_eq!(app.ui.focus, 5);
    tap(
        &mut app,
        settings.x + settings.w / 2,
        settings.y + settings.h / 2,
    );
    assert_eq!(app.ui.page, Page::Settings);
    hover(
        &mut app,
        settings.x + settings.w / 2,
        settings.y + settings.h / 2,
    );
    assert_eq!((app.ui.page, app.ui.focus), (Page::Settings, 0));
    // Both labels must sit inside the new buttons, at a shared left inset,
    // with their visible ink centered (font ascent alone is not ink height).
    for english in [false, true] {
        app.preferences.english = english;
        app.ui.reset(Page::Title);
        app.ui.focus = 1;
        app.input(Input::Confirm).unwrap();
        assert_eq!(app.ui.page, Page::Confirm);
        for focus in 0..2 {
            app.ui.focus = focus;
            app.render_at(160).unwrap();
            for (i, x) in [(0, 486), (1, 297)] {
                let mut ink = Vec::new();
                for y in 303..351 {
                    for px in x + 9..x + 124 {
                        let [r, g, b] = app.media.test_output_rgb(px, y).unwrap();
                        if (i == focus && [r, g, b] == [22, 43, 70])
                            || (i != focus && [r, g, b] == [239, 245, 255])
                        {
                            ink.push((px, y));
                        }
                    }
                }
                let left = ink.iter().map(|p| p.0).min().expect("button label visible");
                let top = ink.iter().map(|p| p.1).min().unwrap();
                let bottom = ink.iter().map(|p| p.1).max().unwrap();
                assert!((x + 11..=x + 20).contains(&left));
                assert!((top + bottom - 653).abs() <= 3, "{top}..{bottom}");
            }
        }
        tap(&mut app, 319, 327);
        assert_eq!((app.ui.page, app.ui.focus), (Page::Title, 1));
    }
    app.ui.reset(Page::Settings);
    app.ui.focus = 1;
    tap(&mut app, 246, 115);
    assert_eq!((app.ui.tab, app.ui.focus), (2, 0));
    let music_volume = app.preferences.volume[1];
    tap(&mut app, 386, 176);
    assert_eq!(app.preferences.volume[0], 50);
    assert_eq!(app.preferences.volume[1], music_volume);
    app.input(Input::L).unwrap();
    assert_eq!(app.ui.tab, 1);
    tap(&mut app, 402, 115);
    assert_eq!((app.ui.tab, app.ui.focus), (4, 0));
    let old_size = app.preferences.font_size;
    tap(&mut app, 441, 171);
    assert!(app.preferences.font_size > old_size);
    tap(&mut app, 500, 337);
    assert_eq!(app.ui.tab, 4);
    assert_eq!(app.preferences.font_size, old_size + 2);
    tap(&mut app, 324, 171);
    assert_eq!(app.preferences.font_size, old_size);
    let before_credits = serde_json::to_value(&app.preferences).unwrap();
    tap(&mut app, 484, 115);
    assert_eq!(
        (app.ui.page, app.ui.tab, app.ui.focus),
        (Page::Settings, 5, 0)
    );
    app.input(Input::Confirm).unwrap();
    app.input(Input::Left).unwrap();
    app.input(Input::Right).unwrap();
    tap(&mut app, 100, 176);
    assert_eq!(
        serde_json::to_value(&app.preferences).unwrap(),
        before_credits
    );
    for english in [false, true] {
        app.preferences.english = english;
        app.render_at(170).unwrap();
        assert_eq!(app.media.test_output_rgb(840, 160).unwrap(), [19, 41, 68]);
    }
    app.input(Input::R).unwrap();
    assert_eq!(app.ui.tab, 0);
    app.input(Input::L).unwrap();
    assert_eq!(app.ui.tab, 5);
    app.input(Input::L).unwrap();
    assert_eq!(app.ui.tab, 4);
    app.input(Input::R).unwrap();
    assert_eq!(app.ui.tab, 5);
    tap(&mut app, 54, 50);
    assert_eq!(app.ui.page, Page::Title);
    app.ui.open(Page::Gallery);
    tap(&mut app, 213, 102);
    assert_eq!(app.ui.tab, 1);
    tap(&mut app, 54, 50);
    assert_eq!(app.ui.page, Page::Title);

    for page in [
        Page::Extras,
        Page::History,
        Page::Help,
        Page::About,
        Page::Affection,
        Page::Data,
        Page::Save,
        Page::Load,
        Page::Music,
        Page::Chart,
    ] {
        app.ui.open(page);
        tap(&mut app, 54, 50);
        assert_eq!(
            app.ui.page,
            Page::Title,
            "{page:?} uses the common back button"
        );
    }

    app.ui.focus = 1;
    app.input(Input::Confirm).unwrap();
    app.input(Input::Left).unwrap();
    assert_eq!(app.ui.focus, 1);
    app.input(Input::Right).unwrap();
    assert_eq!(app.ui.focus, 0);
    tap(&mut app, 572, 327);
    assert_eq!(app.ui.page, Page::Reading);
    app.ui.open(Page::Save);
    app.input(Input::Confirm).unwrap();
    app.ui.reset(Page::Load);
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.ui.page, Page::Confirm);
    tap(&mut app, 482, 327); // Gap between the buttons is not an action.
    assert_eq!(app.ui.page, Page::Confirm);
    tap(&mut app, 572, 327);
    assert_eq!(app.ui.page, Page::Reading);

    // Pause-menu labels use the exact same rows as focus and pointer input.
    app.input(Input::Start).unwrap();
    assert_eq!(app.ui.page, Page::Pause);
    for english in [false, true] {
        app.preferences.english = english;
        for focus in [0, 7] {
            app.ui.focus = focus;
            app.render_at(200).unwrap();
            for i in 0..8 {
                let row = blueglass_native::ui::menu_row_rect(Page::Pause, i);
                let color = if i == focus {
                    [239, 245, 255]
                } else {
                    [186, 209, 235]
                };
                let mut ink = Vec::new();
                for y in row.y + 2..row.y + row.h - 2 {
                    for x in row.x + 3..row.x + 300 {
                        let pixel = app.media.test_output_rgb(x, y).unwrap();
                        if pixel
                            .into_iter()
                            .zip(color)
                            .all(|(actual, expected)| actual.abs_diff(expected) <= 14)
                        {
                            ink.push((x, y));
                        }
                    }
                }
                let left = ink
                    .iter()
                    .map(|&(x, _)| x)
                    .min()
                    .expect("pause label visible");
                let top = ink.iter().map(|&(_, y)| y).min().unwrap();
                let bottom = ink.iter().map(|&(_, y)| y).max().unwrap();
                let midline = 2 * row.y + row.h - 1;
                assert!(
                    (top + bottom - midline).abs() <= 3,
                    "pause row {i}: ink {top}..{bottom}, row starts at {}",
                    row.y
                );
                assert!(
                    (row.x + 11..row.x + 22).contains(&left),
                    "pause row {i}: left inset {} (english={english}, focus={focus})",
                    left - row.x
                );
            }
        }
    }
    let resume = blueglass_native::ui::menu_row_rect(Page::Pause, 0);
    tap(&mut app, resume.x + resume.w - 20, resume.y + resume.h / 2);
    assert_eq!(app.ui.page, Page::Reading);

    // Navigate the marked controls using buttons only.
    app.ui.reset(Page::Title);
    app.ui.open(Page::Settings);
    let old_aspect = app.preferences.aspect;
    app.input(Input::Up).unwrap();
    app.input(Input::Right).unwrap();
    assert_eq!(app.ui.tab, 1, "Up reaches settings tabs; Right changes tab");
    assert_eq!(app.preferences.aspect, old_aspect);
    app.input(Input::Down).unwrap();
    assert_eq!(app.ui.focus, 0);
    let old_speed = app.preferences.cps;
    app.input(Input::Left).unwrap();
    assert_eq!(app.preferences.cps, (old_speed - 5).max(0));
    app.input(Input::Back).unwrap();

    app.ui.open(Page::Gallery);
    app.input(Input::Up).unwrap();
    app.input(Input::Right).unwrap();
    assert_eq!(app.ui.tab, 1);
    app.input(Input::Down).unwrap();
    assert_eq!(app.ui.focus, 0);
    app.input(Input::Down).unwrap();
    assert_eq!(app.ui.focus, 3);
    app.input(Input::Down).unwrap();
    app.input(Input::Right).unwrap();
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.ui.focus, 6, "footer next page also works without touch");
    app.input(Input::Back).unwrap();

    app.ui.open(Page::Music);
    let playing = app.media.music_path();
    app.input(Input::Right).unwrap();
    assert_eq!(app.ui.focus, 10);
    app.input(Input::Right).unwrap();
    assert_eq!(app.ui.focus, 13, "right of play is stop");
    assert_eq!(
        app.media.music_path(),
        playing,
        "moving focus must not switch songs"
    );
    app.input(Input::Down).unwrap();
    assert_eq!(app.ui.focus, 15);
    app.input(Input::Up).unwrap();
    app.input(Input::Up).unwrap();
    assert_eq!(app.ui.focus, 14);
    app.input(Input::Up).unwrap();
    app.input(Input::Confirm).unwrap();
    assert_eq!(
        app.ui.page,
        Page::Title,
        "confirm activates focused return arrow"
    );
    app.shutdown().unwrap();
}
