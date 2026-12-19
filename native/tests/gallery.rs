#![cfg(feature = "media")]
mod support;
use blueglass_native::{
    app::App,
    ir::Value,
    ui::{gallery_rect, Input, Page},
};
use std::path::PathBuf;

#[test]
fn gallery_groups_variants_and_keeps_viewer_in_selected_category() {
    std::env::set_var("SDL_VIDEODRIVER", "dummy");
    std::env::set_var("SDL_AUDIODRIVER", "dummy");
    let root = std::env::var_os("BG_TEST_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    let saves = support::fresh_saves("gallery");
    let mut app = App::new(root.join("local-data"), saves).unwrap();
    app.vm.global.seen_cgs.clear();
    app.vm
        .global
        .vars
        .insert("persistent.unlock_all_routes".into(), Value::Bool(false));
    for name in [
        "ark_e04b", "ark_e05b", "ark_e06a", "ark_e06b", "cel_e02b", "cmo_04b",
    ] {
        app.vm.global.seen_cgs.insert(name.into());
    }
    app.ui.reset(Page::Gallery);
    app.ui.tab = 1; // Arcueid; group 4 = e05a/e05b, first variant remains locked.
    app.ui.focus = 4;
    app.input(Input::Confirm).unwrap();
    assert_eq!(
        app.ui.page,
        Page::Viewer,
        "group opens using first unlocked variant"
    );
    assert_eq!(app.viewer_name().unwrap(), "ark_e05b");
    app.input(Input::Right).unwrap();
    assert_eq!(app.viewer_name().unwrap(), "ark_e06a");
    app.gallery_touch(820, 460).unwrap(); // directly select the second unlocked variant
    assert_eq!(app.viewer_name(), Some("ark_e06b"));
    app.input(Input::Up).unwrap(); // local variant selection does not leave this scene
    assert_eq!(app.viewer_name(), Some("ark_e06a"));
    app.input(Input::Right).unwrap();
    assert_eq!(app.viewer_name().unwrap(), "ark_e06b");
    app.input(Input::Right).unwrap();
    assert_eq!(
        app.viewer_name().unwrap(),
        "ark_e04b",
        "category wraps without leaking Ciel/others"
    );
    app.input(Input::Left).unwrap();
    assert_eq!(
        app.viewer_name().unwrap(),
        "ark_e06b",
        "reverse boundary uses previous scene's last unlocked variant"
    );
    app.input(Input::L).unwrap();
    assert_eq!(
        app.viewer_name().unwrap(),
        "ark_e05b",
        "shoulder skips scenes, not just variants"
    );
    app.input(Input::Back).unwrap();
    assert_eq!(
        (app.ui.page, app.ui.tab, app.ui.focus),
        (Page::Gallery, 1, 4)
    );
    app.ui.focus = 0;
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.ui.page, Page::Gallery, "locked scene cannot open");
    app.vm
        .global
        .vars
        .insert("persistent.unlock_all_routes".into(), Value::Bool(true));
    app.input(Input::Confirm).unwrap();
    assert_eq!(
        app.ui.page,
        Page::Viewer,
        "master unlock applies to gallery"
    );
    assert_eq!(app.viewer_name().unwrap(), "ark_e01");
    app.render().unwrap();
    assert!(app.viewer.unwrap().hud_visible);
    app.input(Input::History).unwrap();
    assert!(!app.viewer.unwrap().hud_visible);
    app.gallery_touch(900, 520).unwrap(); // hidden HUD: any tap restores it, never closes accidentally
    assert!(app.viewer.unwrap().hud_visible);
    assert_eq!(app.ui.page, Page::Viewer);
    app.gallery_touch(200, 520).unwrap(); // next image
    assert_eq!(app.viewer_name(), Some("ark_e02"));
    app.gallery_touch(800, 520).unwrap(); // close, preserving focus/category
    assert_eq!(
        (app.ui.page, app.ui.tab, app.ui.focus),
        (Page::Gallery, 1, 0)
    );
    app.vm
        .global
        .vars
        .insert("persistent.unlock_all_routes".into(), Value::Bool(false));
    let memories = blueglass_native::ui::gallery_category_rect(6);
    app.gallery_touch(memories.x + 10, memories.y - 2).unwrap();
    assert_eq!(app.ui.tab, 1, "the new top gutter is not clickable");
    app.gallery_touch(memories.x + 10, memories.y + 10).unwrap(); // actual 'others' category, not prefix guesses
    assert_eq!(app.ui.tab, 6);
    assert_eq!(
        app.gallery
            .category(0)
            .stats(|name| app.gallery_unlocked(name))
            .unlocked,
        6
    );
    assert_eq!(
        app.gallery
            .category(6)
            .stats(|name| app.gallery_unlocked(name))
            .unlocked,
        1
    );
    assert_eq!(app.gallery.category(0).stats(|_| false).total, 186);
    let cmo = app
        .gallery
        .category(6)
        .scenes
        .iter()
        .position(|s| s.base == "cmo_04")
        .unwrap();
    app.ui.focus = cmo;
    app.input(Input::Confirm).unwrap();
    assert_eq!(app.viewer_name(), Some("cmo_04b"));
    app.render().unwrap(); // cmo_ backgrounds use bg/, not cg/
    app.input(Input::Right).unwrap();
    assert_eq!(
        app.viewer_name(),
        Some("cmo_04b"),
        "one unlocked scene stays in category"
    );
    app.input(Input::Back).unwrap();
    app.ui.focus = 0;
    app.gallery_touch(850, 520).unwrap();
    assert_eq!(app.ui.focus, 6);
    app.gallery_touch(720, 520).unwrap();
    assert_eq!(app.ui.focus, 0);
    app.ui.tab = 1;
    app.ui.focus = 0;
    app.input(Input::Down).unwrap();
    assert_eq!(app.ui.focus, 3);
    app.input(Input::Up).unwrap();
    assert_eq!(app.ui.focus, 0);
    let thumb = gallery_rect(3); // second row/left = grouped e04, only b unlocked
    app.gallery_touch(thumb.x + 10, thumb.y + 10).unwrap();
    assert_eq!(app.viewer_name(), Some("ark_e04b"));
    app.input(Input::Back).unwrap();
    app.render().unwrap();
}
