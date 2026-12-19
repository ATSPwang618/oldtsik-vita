//! Isolated software-SDL captures at fixed animation times, not a performance benchmark.
#[cfg(feature = "test-input")]
fn main() -> Result<(), String> {
    use blueglass_native::{
        app::App,
        ir::Value,
        ui::{Input, Page},
        vm::Vm,
    };
    use std::path::{Path, PathBuf};
    let args: Vec<_> = std::env::args_os().collect();
    if args.len() != 4 {
        return Err("usage: preview_presentation DATA NEW-ISOLATED-SAVES OUTPUT".into());
    }
    let saves = PathBuf::from(&args[2]);
    std::fs::create_dir(&saves).map_err(|e| format!("Isolated save directory must be new: {e}"))?;
    let out = Path::new(&args[3]);
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let mut app = App::new(PathBuf::from(&args[1]), saves)?;
    let shot = |app: &App, name: &str| {
        app.media
            .screenshot(&out.join(format!("{name}.png")).to_string_lossy())
    };
    let sequence = |app: &App, clock: &mut u32, name: &str| -> Result<(), String> {
        for i in 0..20 {
            app.render_at(*clock + i * 16)?;
            shot(app, &format!("{name}-{i:02}"))?;
        }
        *clock += 340;
        Ok(())
    };
    app.preferences.motion = false;
    app.preferences.aspect = 2;
    app.preferences.opacity = 85;
    app.vm = Vm::new(&app.program, "s20")?;
    app.ui.reset(Page::Reading);
    let mut clock = 100;
    for (needle, name) in [
        ("大家身上都有涂鸦", "hospital-continue"),
        ("床头架上的水果刀", "hospital-turn-page"),
    ] {
        let mut found = false;
        for _ in 0..90 {
            app.advance()?;
            if app
                .vm
                .state
                .page
                .last()
                .is_some_and(|line| line.contains(needle))
            {
                assert_eq!(app.vm.state.stage.name, "bg_51b");
                app.render_at(clock)?;
                shot(&app, &format!("{name}-typing"))?;
                app.reveal_text();
                app.render_at(clock + 16)?;
                shot(&app, name)?;
                clock += 40;
                found = true;
                break;
            }
        }
        if !found {
            return Err(format!("Hospital line not found: {needle}"));
        }
    }
    if std::env::var_os("BG_PREVIEW_CURSOR").is_some() {
        app.preferences.motion = true;
        for i in 0..105 {
            app.render_at(1000 + (i * 1000_u32).div_ceil(30))?;
            shot(&app, &format!("reading-cursor-{i:03}"))?;
        }
        return Ok(());
    }
    if std::env::var_os("BG_PREVIEW_READING_ONLY").is_some() {
        app.preferences.opacity = 0;
        app.render_at(clock)?;
        shot(&app, "hospital-ungraded")?;
        app.vm = Vm::new(&app.program, "s500")?;
        for _ in 0..40 {
            app.advance()?;
            app.reveal_text();
            if app.vm.state.stage.name == "bg_01c" && app.vm.state.page.len() >= 2 {
                for (opacity, name) in [(85, "school-night"), (0, "school-night-ungraded")] {
                    app.preferences.opacity = opacity;
                    app.render_at(clock + 16)?;
                    shot(&app, name)?;
                }
                return Ok(());
            }
        }
        return Err("School night scene not found".into());
    }
    app.preferences.motion = true;
    app.input(Input::Start)?;
    sequence(&app, &mut clock, "pause-open")?;
    app.input(Input::Start)?;
    sequence(&app, &mut clock, "pause-close")?;
    app.ui.open(Page::Settings);
    sequence(&app, &mut clock, "settings-open")?;
    app.input(Input::R)?;
    sequence(&app, &mut clock, "settings-forward")?;
    app.input(Input::L)?;
    sequence(&app, &mut clock, "settings-back")?;
    app.ui.open(Page::Load);
    sequence(&app, &mut clock, "load-open")?;
    app.input(Input::R)?;
    sequence(&app, &mut clock, "slots-forward")?;
    app.input(Input::L)?;
    sequence(&app, &mut clock, "slots-back")?;
    app.input(Input::Quit)?;
    sequence(&app, &mut clock, "dialog-open")?;
    app.input(Input::Back)?;
    sequence(&app, &mut clock, "dialog-close")?;
    app.vm
        .global
        .vars
        .insert("persistent.unlock_all_routes".into(), Value::Bool(true));
    app.ui.reset(Page::Gallery);
    app.ui.tab = 1;
    sequence(&app, &mut clock, "gallery-grid")?;
    app.input(Input::Confirm)?;
    assert_eq!(app.ui.page, Page::Viewer);
    sequence(&app, &mut clock, "gallery-open")?;
    app.input(Input::Back)?;
    assert_eq!(
        (app.ui.page, app.ui.tab, app.ui.focus),
        (Page::Gallery, 1, 0)
    );
    sequence(&app, &mut clock, "gallery-close")?;
    app.media.transition_begin()?;
    app.media.image(
        &app.root.join("images/bg/bg_51.png").to_string_lossy(),
        0,
        0,
        960,
        544,
        255,
        2,
    )?;
    app.media.transition_new();
    app.media.image(
        &app.root.join("images/bg/bg_51b.png").to_string_lossy(),
        0,
        0,
        960,
        544,
        255,
        2,
    )?;
    for (classic, kind) in [(false, "sweep"), (true, "classic")] {
        app.preferences.classic_wipes = classic;
        for i in 0..20 {
            app.test_draw_transition_frame("lshutter_mid", i as f64 / 19.)?;
            shot(&app, &format!("{kind}-{i:02}"))?;
        }
    }
    app.media.transition_end();
    println!("Hospital visual samples, differentiated menu routes, and both story transition styles captured.");
    Ok(())
}
#[cfg(not(feature = "test-input"))]
fn main() {
    eprintln!("requires --features test-input");
}
