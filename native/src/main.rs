#[cfg(any(
    test,
    all(any(feature = "media", feature = "native-video"), target_os = "vita")
))]
fn vita_paths(
    data: &std::path::Path,
    is_file: impl Fn(&std::path::Path) -> bool,
) -> (std::path::PathBuf, std::path::PathBuf) {
    let preferred = data.join("Tsukihime-classic");
    let legacy = data.join("blueglass-native");
    let saves = preferred.join("saves");
    // An older asset installation can still boot. Check for story data rather
    // than a directory: saving can create the canonical folder on its own.
    let root = if !is_file(&preferred.join(blueglass_native::pak::NAME))
        && !is_file(&preferred.join("story.json"))
        && is_file(&legacy.join("story.json"))
    {
        legacy
    } else {
        preferred
    };
    (root, saves)
}

#[cfg(any(feature = "media", all(target_os = "vita", feature = "native-video")))]
fn run() -> Result<(), String> {
    use blueglass_native::{
        app::App,
        ui::{Input, Page},
    };
    use std::path::PathBuf;
    let mut profiler = blueglass_native::frame_profile::runtime::Profiler::new();
    let args: Vec<String> = std::env::args().collect();
    #[cfg(not(target_os = "vita"))]
    let saves = args
        .get(2)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("validation/native-saves"));
    use blueglass_native::startup::{self, Action, DiagnosticMedia};
    let smoke = args.iter().any(|arg| arg == "--smoke");
    // Portable CI builds deliberately omit the private images.
    #[cfg(target_os = "vita")]
    let show_intro = !smoke
        && blueglass_native::intro::VITA_LOGOS
            .iter()
            .any(|path| std::path::Path::new(path).is_file());
    #[cfg(not(target_os = "vita"))]
    let show_intro = false;
    let mut app = loop {
        #[cfg(target_os = "vita")]
        let (root, saves) = vita_paths(std::path::Path::new("ux0:data"), std::path::Path::is_file);
        #[cfg(not(target_os = "vita"))]
        let root = args
            .get(1)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("local-data"));
        match startup::open_with_title_music(root.clone(), saves.clone(), !show_intro) {
            Ok(app) => {
                blueglass_native::diagnostic_log::write(
                    blueglass_native::diagnostic_log::Level::Info,
                    format_args!(
                        "DATA ready root={} saves={}",
                        root.display(),
                        saves.display()
                    ),
                );
                break app;
            }
            Err(report) if smoke => return Err(report.details.join("; ")),
            Err(report) => {
                blueglass_native::diagnostic_log::write(
                    blueglass_native::diagnostic_log::Level::Error,
                    format_args!("DATA setup failed: {}", report.details.join("; ")),
                );
                eprintln!("Data setup: {}", report.details.join("; "));
                let screen = DiagnosticMedia::new()?;
                if screen.wait(&report, &root) == Action::Exit {
                    return Ok(());
                }
            }
        }
    };
    if show_intro {
        use blueglass_native::intro;
        match intro::play(&app.media, intro::VITA_LOGOS) {
            Ok(false) => return Ok(()),
            Ok(true) => (),
            Err(error) => {
                blueglass_native::diagnostic_log::write(
                    blueglass_native::diagnostic_log::Level::Warn,
                    format_args!("LOGOS {error}"),
                );
                eprintln!("Startup logos: {error}");
            }
        }
        app.start_title_music();
    }
    if let Some(index) = args.iter().position(|s| s == "--smoke") {
        let folder = PathBuf::from(
            args.get(index + 1)
                .ok_or("--smoke needs output directory")?,
        );
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let shot = |app: &App, name: &str| {
            app.render()?;
            app.media.delay(240);
            app.checkpoint(&folder.join(name).to_string_lossy())
        };
        shot(&app, "01-title.png")?;
        let unlock = "persistent.unlock_all_routes";
        let old_unlock = app
            .vm
            .global
            .vars
            .insert(unlock.into(), blueglass_native::ir::Value::Bool(true));
        shot(&app, "01-title-eclipse.png")?;
        if let Some(value) = old_unlock {
            app.vm.global.vars.insert(unlock.into(), value);
        } else {
            app.vm.global.vars.remove(unlock);
        }
        app.input(Input::Right)?;
        app.input(Input::Confirm)?;
        shot(&app, "01-new-story-confirm.png")?;
        app.input(Input::Confirm)?;
        for _ in 0..15 {
            app.advance()?;
        }
        app.reveal_text();
        shot(&app, "02-reading.png")?;
        app.input(Input::Start)?;
        shot(&app, "03-pause.png")?;
        app.input(Input::Up)?;
        assert_eq!(app.ui.focus_zone, blueglass_native::ui::FocusZone::Back);
        app.input(Input::Down)?;
        app.ui.open(Page::Settings);
        shot(&app, "04-settings.png")?;
        app.input(Input::R)?;
        shot(&app, "05-reading-settings.png")?;
        app.ui.open(Page::Save);
        shot(&app, "06-save.png")?;
        app.input(Input::Confirm)?;
        if app.ui.page == Page::Confirm {
            app.input(Input::Confirm)?;
        }
        let saved = app.vm.state.clone();
        app.ui.reset(Page::Load);
        app.input(Input::Confirm)?;
        shot(&app, "06-load-confirm.png")?;
        app.input(Input::Confirm)?;
        assert_eq!(app.vm.state.pc, saved.pc);
        assert_eq!(app.vm.state.stage, saved.stage);
        shot(&app, "07-reloaded.png")?;
        app.input(Input::Start)?;
        app.ui.open(Page::Settings);
        for i in 0..blueglass_native::ui::SETTINGS_TAB_COUNT {
            app.ui.tab = i;
            shot(&app, &format!("settings-{i}.png"))?;
        }
        app.preferences.english = true;
        shot(&app, "settings-about-en.png")?;
        app.preferences.english = false;
        app.ui.reset(Page::Music);
        app.ui.focus = 7;
        app.input(Input::Confirm)?;
        app.music_touch(634, 358)?;
        app.ui.focus = 7;
        shot(&app, "music-redesign.png")?;
        app.ui.focus = 10;
        app.input(Input::Confirm)?;
        app.input(Input::Confirm)?;
        app.ui.focus = 12;
        app.input(Input::Confirm)?;
        app.vm.global.seen_cgs.insert("ark_e01".into());
        app.vm.global.seen_cgs.insert("ark_e02".into());
        app.ui.reset(Page::Gallery);
        app.input(Input::Confirm)?;
        assert_eq!(app.ui.page, Page::Viewer);
        shot(&app, "08-viewer.png")?;
        app.input(Input::Right)?;
        app.input(Input::Back)?;
        for name in ["ark_e04b", "ark_e05a", "ark_e05b", "cel_e02b", "cmo_04b"] {
            app.vm.global.seen_cgs.insert(name.into());
        }
        app.ui.tab = 1;
        app.ui.focus = 4;
        shot(&app, "14-gallery-grouped.png")?;
        app.input(Input::Confirm)?;
        assert_eq!(app.viewer_name(), Some("ark_e05a"));
        shot(&app, "15-gallery-variant-a.png")?;
        app.input(Input::Right)?;
        assert_eq!(app.viewer_name(), Some("ark_e05b"));
        shot(&app, "16-gallery-variant-b.png")?;
        app.input(Input::History)?;
        shot(&app, "17-gallery-clean.png")?;
        app.gallery_touch(900, 520)?;
        assert!(app.viewer.as_ref().is_some_and(|v| v.hud_visible));
        app.input(Input::R)?;
        assert_eq!(app.viewer_name(), Some("ark_e01"));
        app.input(Input::Back)?;
        assert_eq!((app.ui.tab, app.ui.focus), (1, 4));
        app.ui.tab = 6;
        app.ui.focus = app
            .gallery
            .category(6)
            .scenes
            .iter()
            .position(|s| s.base == "cmo_04")
            .ok_or("Missing memory group")?;
        shot(&app, "18-gallery-memories.png")?;
        app.input(Input::Confirm)?;
        assert_eq!(app.viewer_name(), Some("cmo_04b"));
        shot(&app, "19-gallery-memory-viewer.png")?;
        app.input(Input::Back)?;
        app.vm.global.vars.insert(
            "persistent.unlock_all_routes".into(),
            blueglass_native::ir::Value::Bool(true),
        );
        app.ui.tab = 1;
        app.ui.focus = 4;
        shot(&app, "20-gallery-master-unlock.png")?;
        app.vm.global.vars.insert(
            "persistent.unlock_all_routes".into(),
            blueglass_native::ir::Value::Bool(false),
        );

        for page in [
            Page::Load,
            Page::Extras,
            Page::Chart,
            Page::Gallery,
            Page::Music,
            Page::History,
            Page::Affection,
            Page::Help,
            Page::About,
            Page::Data,
        ] {
            app.ui.reset(page);
            shot(&app, &format!("{:?}.png", page))?;
        }
        // Bounded true-script visual traversal, not a full-route test.
        app.vm = blueglass_native::vm::Vm::new(&app.program, "f20")?;
        app.ui.reset(Page::Reading);
        for _ in 0..25 {
            app.advance()?;
        }
        app.reveal_text();
        shot(&app, "09-prologue-scene.png")?;
        // First choice from f21 includes real dialogue/background/affection updates.
        app.vm = blueglass_native::vm::Vm::new(&app.program, "f21")?;
        for _ in 0..500 {
            app.advance()?;
            if !app.choices.is_empty() {
                break;
            }
        }
        assert!(!app.choices.is_empty(), "real branch must reach choice");
        app.reveal_text();
        shot(&app, "10-real-choice.png")?;
        app.input(Input::Confirm)?;
        app.reveal_text();
        shot(&app, "11-after-choice.png")?;
        app.input(Input::Left)?;
        shot(&app, "12-rollback-choice.png")?;
        app.preferences.english = true;
        app.ui.reset(Page::Settings);
        shot(&app, "13-settings-en.png")?;
        app.ui.reset(Page::Gallery);
        app.ui.tab = 1;
        app.ui.focus = 4;
        // The later real-script smoke deliberately creates new VMs; seed this independent UI case explicitly.
        for name in ["ark_e05a", "ark_e05b"] {
            app.vm.global.seen_cgs.insert(name.into());
        }
        app.status.clear();
        shot(&app, "21-gallery-en.png")?;
        app.input(Input::Confirm)?;
        assert_eq!(
            app.ui.page,
            Page::Viewer,
            "English viewer capture must actually enter the viewer"
        );
        assert_eq!(app.viewer_name(), Some("ark_e05a"));
        shot(&app, "22-gallery-viewer-en.png")?;

        app.preferences.english = false;
        app.status.clear();
        app.ui.reset(Page::Chart);
        assert!(app.chart_select("com_00"));
        for (tab, name) in [
            (0, "chart-redesign-all.png"),
            (1, "chart-redesign-near.png"),
            (2, "chart-redesign-far.png"),
            (9, "chart-redesign-extra.png"),
        ] {
            app.ui.tab = tab;
            app.ui.focus = 0;
            shot(&app, name)?;
        }
        app.ui.tab = 0;

        assert!(app.chart_select("com_05"));
        shot(&app, "23-chart-cross-route.png")?;
        app.input(Input::Confirm)?;
        assert_eq!(app.ui.page, Page::ChartDetail);
        shot(&app, "24-chart-locked-story.png")?;
        app.input(Input::R)?;
        shot(&app, "25-chart-branch-preset.png")?;
        app.input(Input::R)?;
        shot(&app, "26-chart-connections.png")?;
        app.ui.focus = 3; // previous + two successors: select Akiha split
        app.input(Input::Confirm)?;
        assert_eq!(app.ui.page, Page::Chart);
        assert_eq!(
            app.chart.nodes[app.chart_selected().ok_or("No chart node")?].id,
            "aki_01"
        );
        shot(&app, "27-chart-far-branch.png")?;
        app.input(Input::History)?;
        assert_eq!(app.chart_selected(), app.chart.current(&app.vm));
        shot(&app, "28-chart-locate-current.png")?;
        app.vm.global.vars.insert(
            "persistent.unlock_all_routes".into(),
            blueglass_native::ir::Value::Bool(true),
        );
        assert!(app.chart_select("arc_08"));
        shot(&app, "29-chart-ending-fork.png")?;
        assert!(app.chart_select("ext_07"));
        shot(&app, "30-chart-eclipse-page1.png")?;
        app.chart_touch(800, 120)?; // opens the same details pane as Confirm
        shot(&app, "31-chart-eclipse-page2.png")?;
        app.input(Input::R)?;
        app.input(Input::R)?;
        for _ in 0..9 {
            app.input(Input::Down)?;
        }
        assert_eq!(app.ui.focus, 9);
        shot(&app, "32-chart-eclipse-links-scroll.png")?;
        app.preferences.english = true;
        app.ui.reset(Page::Chart);
        assert!(app.chart_select("ciel_03"));
        shot(&app, "33-chart-en.png")?;
        app.input(Input::Confirm)?;
        shot(&app, "34-chart-story-en.png")?;
        app.input(Input::R)?;
        shot(&app, "35-chart-preset-en.png")?;
        app.input(Input::Confirm)?;
        assert_eq!(app.ui.page, Page::Confirm);
        shot(&app, "36-chart-jump-confirm.png")?;
        app.input(Input::Confirm)?;
        assert_eq!(app.ui.page, Page::Reading);
        assert!(app.vm.state.stack.len() < 3);
        assert_eq!(
            app.vm.get("current_fc_node_id"),
            blueglass_native::ir::Value::Text("ciel_03".into())
        );
        app.reveal_text();
        shot(&app, "37-chart-real-jump.png")?;
        // Progress-page smoke uses synthetic values only in this isolated validation save directory.
        app.vm.global.seen_labels.clear();
        for ending in blueglass_native::affection::ENDINGS {
            app.vm.global.vars.insert(
                format!("persistent.{}", ending.flag),
                blueglass_native::ir::Value::Number(0.0),
            );
        }
        app.vm.global.vars.insert(
            "persistent.unlock_all_routes".into(),
            blueglass_native::ir::Value::Bool(false),
        );
        app.vm.state.vars.insert(
            "ark_regard".into(),
            blueglass_native::ir::Value::Number(7.0),
        );
        app.preferences.english = false;
        app.input(Input::Start)?;
        app.ui.focus = 5;
        app.input(Input::Confirm)?;
        assert_eq!(app.ui.page, Page::Affection);
        assert!(app.affection_live());
        shot(&app, "38-affection-arc-normal.png")?;
        app.vm.state.vars.insert(
            "ark_regard".into(),
            blueglass_native::ir::Value::Number(8.0),
        );
        assert!(app.affection_state(0).warm);
        shot(&app, "39-affection-arc-warm.png")?;
        app.ui.focus = 4;
        app.vm.state.vars.insert(
            "kohaku_regard".into(),
            blueglass_native::ir::Value::Number(9.0),
        );
        shot(&app, "40-affection-kohaku-overflow.png")?;
        app.vm.global.seen_labels.insert("s412".into());
        app.ui.focus = 3;
        shot(&app, "41-affection-hisui-ending.png")?;
        app.input(Input::Confirm)?;
        assert_eq!((app.ui.tab, app.ui.focus), (1, 6));
        app.input(Input::Down)?;
        app.input(Input::Down)?;
        app.input(Input::Down)?;
        shot(&app, "42-endings-partial-scroll.png")?;
        app.input(Input::Confirm)?;
        assert_eq!(app.ui.page, Page::ChartDetail);
        shot(&app, "43-endings-chart-detail.png")?;
        app.input(Input::Back)?;
        assert_eq!((app.ui.page, app.ui.focus), (Page::Affection, 9));
        app.vm.global.vars.insert(
            "persistent.unlock_all_routes".into(),
            blueglass_native::ir::Value::Bool(true),
        );
        app.preferences.english = true;
        shot(&app, "44-endings-master-en.png")?;
        app.ui.reset(Page::Title);
        app.ui.open(Page::Extras);
        app.ui.open(Page::Affection);
        assert!(!app.affection_live());
        assert_eq!(app.affection_state(0).value, 0);
        shot(&app, "45-affection-menu-masked-en.png")?;
        app.vm.global.vars.insert(
            "persistent.unlock_all_routes".into(),
            blueglass_native::ir::Value::Bool(false),
        );
        for ending in blueglass_native::affection::ENDINGS {
            app.vm.global.vars.insert(
                format!("persistent.{}", ending.flag),
                blueglass_native::ir::Value::Number(1.0),
            );
        }
        app.ui.tab = 1;
        app.ui.focus = 9;
        assert_eq!(app.vm.cleared_count(), 9);
        assert!(app.vm.gate("is_tsukishoku_unlocked"));
        shot(&app, "46-endings-nine-cleared-en.png")?;
        app.ui.reset(Page::Reading);
        app.ui.open(Page::Affection);
        app.preferences.english = true;
        app.ui.focus = 2;
        shot(&app, "47-affection-akiha-en.png")?;

        // Isolated synthetic NVL overflow fixture; never reached in normal launch.
        use blueglass_native::ir::{Instruction, Op};
        app.preferences.english = false;
        app.preferences.font_size = 24;
        app.ui.reset(Page::Reading);
        app.vm.state.page = (1..=10)
            .map(|i| format!("{i:02}　庭園裡看得見月光。"))
            .collect();
        app.vm.state.pc = app.program.ops.len();
        for op in [
            Op::Text {
                text: "11　翻到下一屏，{color=#f3d89e}月光{/color}還在。".into(),
            },
            Op::Text {
                text: "12　新的一段接在這一屏，不回到開頭。".into(),
            },
        ] {
            app.program.ops.push(Instruction {
                file: "smoke/nvl-pagination".into(),
                line: 1,
                op,
            });
            app.advance()?;
            app.reveal_text();
            assert_eq!(app.read_page, 1);
        }
        shot(&app, "48-nvl-screen-two.png")?;
        app.input(Input::L)?;
        assert_eq!(app.read_page, 0);
        shot(&app, "49-nvl-screen-one.png")?;
        app.vm.state.page = vec![
            "「——這種事——根本、無所謂」\n「……已經，不能再和志貴見面了。\n　對不起，打破了約定」"
                .into(),
            "　……那種事，根本無所謂。".into(),
        ];
        app.read_page = 0;
        app.preferences.font = 3;
        app.preferences.font_size = 24;
        app.preferences.line_gap = 16;
        app.preferences.tracking = 2;
        app.preferences.reading_contrast = true;
        app.preferences.opacity = 30;
        app.vm.state.stage = blueglass_native::vm::Stage {
            kind: "cg".into(),
            name: "ark_e05a".into(),
            ..Default::default()
        };
        app.vm.state.pc = app.program.ops.len();
        app.program.ops.push(Instruction {
            file: "smoke/typography".into(),
            line: 1,
            op: Op::Text {
                text: "　我只是——想要你，在我身邊而已。".into(),
            },
        });
        app.advance()?;
        app.reveal_text();
        shot(&app, "50-nvl-jinling-bold.png")?;
        app.preferences.font = 4;
        shot(&app, "51-nvl-jinling-fine.png")?;
        app.ui.reset(Page::Settings);
        app.ui.tab = 3;
        shot(&app, "settings-touch-rollback.png")?;
        app.ui.reset(Page::Settings);
        app.ui.tab = 4;
        shot(&app, "52-font-settings.png")?;
        app.ui.reset(Page::Data);
        app.input(Input::Confirm)?;
        app.update()?;
        shot(&app, "53-data-audit-progress.png")?;
        for _ in 0..30_000 {
            if app.data_result().is_some() {
                break;
            }
            app.update()?;
        }
        let (problems, total) = app
            .data_result()
            .ok_or("Asset manifest did not finish in smoke")?;
        assert_eq!(
            problems, 0,
            "local-data manifest has {problems}/{total} issues"
        );
        assert!(total > 600);
        shot(&app, "54-data-audit-complete.png")?;
        app.shutdown()?;
        println!("Host smoke captured; cache bytes {:?}", app.media.stats());
        return Ok(());
    }
    blueglass_native::diagnostic_log::write(
        blueglass_native::diagnostic_log::Level::Info,
        format_args!("UI ready"),
    );
    let mut logged_page = app.ui.page;
    while !app.quit {
        let screen_before = blueglass_native::frame_profile::Screen::from(&app.ui);
        let suspended_before = app.suspended();
        let start = profiler.begin();
        if let Err(e) = app.poll().and_then(|_| app.update()) {
            app.status = e;
            app.auto = false;
            app.skip = false;
            eprintln!("{}", app.status);
            return Err(format!(
                "update page={:?} next_pc={}: {}",
                app.ui.page, app.vm.state.pc, app.status
            ));
        }
        let updated = profiler.mark();
        app.render().map_err(|e| {
            format!(
                "render page={:?} next_pc={} font={} size={} tracking={} motion={}: {e}",
                app.ui.page,
                app.vm.state.pc,
                app.preferences.font,
                app.preferences.font_size,
                app.preferences.tracking,
                app.preferences.motion
            )
        })?;
        let rendered = profiler.mark();
        app.media.present();
        let presented = profiler.mark();
        app.media.pace_frame();
        app.media.check_error().map_err(|e| {
            format!(
                "present page={:?} next_pc={}: {e}",
                app.ui.page, app.vm.state.pc
            )
        })?;
        let paced = profiler.mark();
        profiler.finish(
            screen_before,
            blueglass_native::frame_profile::Screen::from(&app.ui),
            !suspended_before && !app.suspended(),
            [start, updated, rendered, presented, paced],
        );
        if app.ui.page != logged_page {
            blueglass_native::diagnostic_log::write(
                blueglass_native::diagnostic_log::Level::Info,
                format_args!("UI page {:?} -> {:?}", logged_page, app.ui.page),
            );
            logged_page = app.ui.page;
        }
    }
    app.shutdown()
}
#[cfg(all(not(feature = "media"), not(feature = "native-frontend")))]
fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    if let Some(path) = args.get(1) {
        let p = blueglass_native::ir::Program::load(std::path::Path::new(path))?;
        let mut vm = blueglass_native::vm::Vm::new(&p, "start")?;
        for _ in 0..100 {
            let e = vm.run(&p)?;
            println!("{e:?}");
            if matches!(
                e,
                blueglass_native::vm::Event::Choice(_) | blueglass_native::vm::Event::End
            ) {
                break;
            }
        }
    } else {
        println!("BlueGlass Native: build --features media for controller UI");
    }
    Ok(())
}
#[cfg(all(
    feature = "native-frontend",
    not(all(target_os = "vita", feature = "native-video"))
))]
fn run() -> Result<(), String> {
    Err("The native game entry requires the Vita target with native-video; host native-frontend/native-audio are library-test backends. Use media for the Windows/host game.".into())
}
fn main() {
    use blueglass_native::diagnostic_log::{self as log, Level};
    log::start();
    #[cfg(feature = "media")]
    blueglass_native::platform::Media::apply_default_clocks();
    let result = run();
    if let Err(e) = &result {
        log::write(Level::Error, format_args!("FATAL {e}"));
        eprintln!("BlueGlass error: {e}");
    }
    let logger_joined = log::stop();
    #[cfg(target_os = "vita")]
    if !logger_joined {
        // A blocked log transport must not leave libc exit racing live pthread
        // TLS destructors. Kernel process termination closes the whole process
        // without walking libc atexit state. Do not cancel/free another thread.
        extern "C" {
            fn sceKernelExitProcess(status: i32) -> !;
        }
        unsafe { sceKernelExitProcess(if result.is_err() { 1 } else { 0 }) }
    }
    #[cfg(not(target_os = "vita"))]
    let _ = logger_joined;
    if result.is_err() {
        std::process::exit(1);
    }
}

#[cfg(test)]
mod vita_layout_tests {
    use super::vita_paths;
    use std::path::Path;

    #[test]
    fn a_save_only_canonical_directory_does_not_hide_legacy_assets() {
        let ux0 = Path::new("ux0:data");
        let canonical = ux0.join("Tsukihime-classic");
        let legacy = ux0.join("blueglass-native");
        // Both directories exist after the first save, but only legacy has story data.
        assert_eq!(
            vita_paths(ux0, |p| p == legacy.join("story.json")),
            (legacy, canonical.join("saves"))
        );
    }

    #[test]
    fn prefers_named_pack_without_displacing_legacy_installations() {
        let ux0 = Path::new("ux0:data");
        let new = ux0.join("Tsukihime-classic");
        let legacy = ux0.join("blueglass-native");
        for files in [
            vec![],
            vec![new.join("story.json")],
            vec![new.join("story.json"), legacy.join("story.json")],
            vec![
                new.join(blueglass_native::pak::NAME),
                legacy.join("story.json"),
            ],
        ] {
            assert_eq!(
                vita_paths(ux0, |p| files.iter().any(|file| file == p)),
                (new.clone(), new.join("saves"))
            );
        }
    }
}
