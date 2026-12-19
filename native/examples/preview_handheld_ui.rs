//! Local dummy-SDL visual verification; uses an explicitly isolated save directory.
#[cfg(feature = "media")]
fn main() -> Result<(), String> {
    use blueglass_native::{
        app::App,
        ui::{Input, Page},
    };
    let args: Vec<_> = std::env::args().collect();
    if args.len() != 4 {
        return Err("usage: preview_handheld_ui DATA ISOLATED-SAVES OUTPUT".into());
    }
    let out = std::path::Path::new(&args[3]);
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let mut app = App::new(args[1].clone().into(), args[2].clone().into())?;
    let shot = |app: &App, name: &str| -> Result<(), String> {
        app.render()?;
        app.media.delay(260);
        app.render()?;
        app.media.screenshot(out.join(name).to_str().unwrap())
    };
    let seq = |app: &App, name: &str| -> Result<(), String> {
        let start = app.media.ticks();
        for i in 0..16 {
            app.render_at(start.wrapping_add(i * 16))?;
            app.media
                .screenshot(out.join(format!("{name}-{i:02}.png")).to_str().unwrap())?;
            app.media.present();
        }
        println!(
            "{name} captured in {} ms",
            app.media.ticks().wrapping_sub(start)
        );
        Ok(())
    };
    app.preferences.motion = false;
    app.input(Input::Confirm)?;
    app.input(Input::Confirm)?;
    for _ in 0..16 {
        app.advance()?;
    }
    app.reveal_text();
    shot(&app, "story-jinling-bold.png")?;
    app.ui.open(Page::Save);
    shot(&app, "save-empty.png")?;
    app.input(Input::Confirm)?;
    if app.ui.page == Page::Confirm {
        app.input(Input::Confirm)?;
    }
    app.status.clear();
    app.ui.reset(Page::Load);
    shot(&app, "load-populated.png")?;
    app.preferences.motion = true;
    app.ui.reset(Page::Title);
    shot(&app, "title.png")?;
    app.ui.open(Page::Settings);
    seq(&app, "open-settings")?;
    app.input(Input::R)?;
    seq(&app, "settings-tab")?;
    app.ui.tab = 4;
    app.preferences.font = 0;
    shot(&app, "font-old-preference.png")?;
    app.ui.focus = 5;
    app.input(Input::Confirm)?;
    shot(&app, "font-recommended.png")?;
    let info = app.media.font_info(4, "月");
    println!("Selected body font: {info:?}");
    app.status.clear();
    app.ui.reset(Page::Load);
    shot(&app, "compact-load.png")?;
    app.ui.focus = 1;
    seq(&app, "save-focus")?;
    app.ui.reset(Page::Settings);
    app.ui.tab = 3;
    app.ui.focus = 3;
    shot(&app, "controls.png")?;
    app.input(Input::Confirm)?;
    seq(&app, "confirm-open")?;
    shot(&app, "confirm.png")?;
    app.input(Input::Back)?;
    seq(&app, "confirm-close")?;
    app.ui.reset(Page::Reading);
    app.reveal_text();
    shot(&app, "story-after-recommendation.png")?;
    app.shutdown()?;
    Ok(())
}
#[cfg(not(feature = "media"))]
fn main() {
    eprintln!("requires --features media");
}
