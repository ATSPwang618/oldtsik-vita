//! Replay the VM auditor's earned campaign through real App inputs and SDL.
//! Accelerates confirmations and disables motion, but does not skip script ops.
#[cfg(feature = "media")]
mod actual {
    use blueglass_native::{
        app::App,
        ir::Value,
        ui::{Input, Page},
        vm::Event,
    };
    use serde::{Deserialize, Serialize};
    use std::{
        collections::{BTreeMap, BTreeSet},
        fs,
        path::PathBuf,
        time::{Instant, SystemTime, UNIX_EPOCH},
    };
    #[derive(Deserialize)]
    struct InputReport {
        source_id: String,
        campaign: Vec<Route>,
        #[serde(default)]
        supplemental: Vec<Route>,
        #[serde(default)]
        resume_from: Option<PathBuf>,
    }
    #[derive(Deserialize)]
    struct Route {
        ending: String,
        entry: String,
        choices: Vec<Pick>,
    }
    #[derive(Deserialize)]
    struct Pick {
        pc: usize,
        visible: usize,
        original: usize,
    }
    #[derive(Serialize)]
    struct Outcome {
        ending: String,
        texts: usize,
        confirmations: usize,
        choices: usize,
        renders: usize,
        save_restore_checks: usize,
        resumed_choices: usize,
        final_page: String,
        elapsed_seconds: f64,
        status: String,
    }
    pub fn run() -> Result<(), String> {
        let root = std::env::var_os("BG_TEST_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
        let data = std::env::args()
            .nth(1)
            .map(PathBuf::from)
            .unwrap_or(root.join("local-data"));
        let variant = std::env::args()
            .nth(2)
            .unwrap_or_else(|| std::env::consts::OS.into());
        if !variant
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-')
        {
            return Err("unsafe variant name".into());
        }
        let out = root.join("validation/full-routes");
        fs::create_dir_all(&out).map_err(|e| e.to_string())?;
        let input: InputReport = serde_json::from_slice(
            &fs::read(
                std::env::args()
                    .nth(3)
                    .map(PathBuf::from)
                    .unwrap_or_else(|| out.join("vm-report.json")),
            )
            .map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis();
        let saves = out.join(format!("{variant}-{unique}-saves"));
        let screens = out.join(format!("{variant}-screens"));
        fs::create_dir_all(&screens).map_err(|e| e.to_string())?;
        if let Some(source) = &input.resume_from {
            let source = source.canonicalize().map_err(|e| e.to_string())?;
            if !source.starts_with(out.canonicalize().map_err(|e| e.to_string())?) {
                return Err("refuse resume path outside audit directory".into());
            }
            fs::create_dir(&saves).map_err(|e| e.to_string())?;
            for file in fs::read_dir(source).map_err(|e| e.to_string())? {
                let file = file.map_err(|e| e.to_string())?;
                if file.file_type().map_err(|e| e.to_string())?.is_file() {
                    fs::copy(file.path(), saves.join(file.file_name()))
                        .map_err(|e| e.to_string())?;
                }
            }
        }
        let mut app = App::new(data, saves.clone())?;
        if app.program.source_id != input.source_id {
            return Err("audit story identity differs".into());
        }
        // Test accelerated reading using production inputs. No preset/gate/score injection.
        app.preferences.motion = false;
        app.preferences.cps = 0;
        app.preferences.aspect = 2;
        let mut outcomes = vec![];
        let mut branch_cache = BTreeMap::<Vec<(usize, usize)>, PathBuf>::new();
        let cache_dir = saves.join("branch-cache");
        let mut rendered_labels = BTreeSet::new();
        let mut errors = vec![];
        let expected_routes = input.campaign.len() + input.supplemental.len();
        for route in input.campaign.iter().chain(&input.supplemental) {
            let clock = Instant::now();
            eprintln!("APP {}: starting {}", variant, route.ending);
            if app.ui.page != Page::Title {
                return Err("previous route did not return to title".into());
            }
            if app.vm.get("persistent.unlock_all_routes").truth() {
                return Err("master unlock must stay false".into());
            }
            let coverage_run = route.ending.starts_with("coverage-");
            let keys: Vec<_> = route.choices.iter().map(|p| (p.pc, p.visible)).collect();
            let cached = if coverage_run {
                (0..route.choices.len()).rev().find_map(|len| {
                    branch_cache
                        .get(&keys[..len])
                        .map(|path| (len, path.clone()))
                })
            } else {
                None
            };
            let mut resume_at = 0;
            if let Some((len, cached)) = cached {
                fs::copy(cached, saves.join("quick.json")).map_err(|e| e.to_string())?;
                app.ui.focus = 2;
                app.input(Input::Confirm)?;
                if app.ui.page != Page::Load {
                    return Err("load page not opened".into());
                }
                app.ui.focus = blueglass_native::ui::QUICK_SLOT_FOCUS;
                app.input(Input::Confirm)?;
                if app.ui.page == Page::Confirm {
                    app.ui.focus = 0;
                    app.input(Input::Confirm)?;
                }
                if app.ui.page != Page::Reading {
                    return Err(format!(
                        "coverage branch checkpoint failed to load: page={:?}, status={}, focus={}",
                        app.ui.page, app.status, app.ui.focus
                    ));
                }
                resume_at = len;
            } else if route.entry == "start" {
                app.ui.focus = 1;
                app.input(Input::Confirm)?;
                if app.ui.page != Page::Confirm {
                    return Err("new-game confirmation missing".into());
                }
                app.ui.focus = 0;
                app.input(Input::Confirm)?;
            } else if route.entry == "eclipse" {
                if !app.vm.gate("is_tsukishoku_unlocked") {
                    return Err("Eclipse did not unlock from earned completions".into());
                }
                app.ui.open(Page::Extras);
                app.ui.focus = 7;
                app.input(Input::Confirm)?;
            } else {
                return Err("unapproved route entry".into());
            }
            let (mut at, mut texts, mut inputs, mut renders, mut saves_checked) =
                (resume_at, 0, 0, 0, 0);
            let mut text_pc = usize::MAX;
            while app.ui.page == Page::Reading {
                inputs += 1;
                if inputs > 250_000 {
                    return Err(format!(
                        "APP input budget {} at {}",
                        route.ending, app.vm.state.label
                    ));
                }
                if inputs % 2000 == 0 {
                    eprintln!(
                        "APP {}: {inputs} inputs, {texts} texts, choice {at}/{}, {}",
                        route.ending,
                        route.choices.len(),
                        app.vm.state.label
                    );
                }
                if matches!(app.wait, Some(Event::Text(_))) && text_pc != app.vm.state.pc {
                    texts += 1;
                    text_pc = app.vm.state.pc;
                }
                if rendered_labels.insert(app.vm.state.label.clone()) {
                    app.reveal_text();
                    app.render()?;
                    app.media.present();
                    renders += 1;
                }
                if app.vm.state.pending_choice.is_some() {
                    let pick = route
                        .choices
                        .get(at)
                        .ok_or("unexpected extra choice in App replay")?;
                    if app.vm.state.pending_choice != Some(pick.pc) {
                        return Err(format!(
                            "APP choice mismatch {} at index {at}, expected {}, got {:?}",
                            route.ending, pick.pc, app.vm.state.pending_choice
                        ));
                    }
                    if app.vm.choices(&app.program)?.get(pick.visible).map(|x| x.0)
                        != Some(pick.original)
                    {
                        return Err("APP visible choice mismatch".into());
                    }
                    // Every choice crosses the actual quick-save/load UI and decoder, not just VM serialization.
                    app.input(Input::QuickSave)?;
                    if coverage_run && !branch_cache.contains_key(&keys[..at]) {
                        fs::create_dir_all(&cache_dir).map_err(|e| e.to_string())?;
                        let cached = cache_dir.join(format!("{}.json", branch_cache.len()));
                        fs::copy(saves.join("quick.json"), &cached).map_err(|e| e.to_string())?;
                        branch_cache.insert(keys[..at].to_vec(), cached);
                    }
                    let checkpoint = app.vm.state.clone();
                    app.input(Input::QuickLoad)?;
                    if app.ui.page != Page::Confirm {
                        return Err("quick-load modal missing".into());
                    }
                    app.ui.focus = 0;
                    app.input(Input::Confirm)?;
                    let mut restored = app.vm.state.clone();
                    // Real mixer seek/capture advances fractional playback time during load.
                    restored.audio.music_position = checkpoint.audio.music_position;
                    restored.audio.ambient_position = checkpoint.audio.ambient_position;
                    if restored != checkpoint {
                        fs::write(out.join(format!("{variant}-restore-difference.json")),serde_json::to_vec_pretty(&serde_json::json!({"pc":pick.pc,"before":checkpoint,"after":app.vm.state})).unwrap()).map_err(|e|e.to_string())?;
                        return Err(format!("APP quick-load state changed at {}", pick.pc));
                    }
                    saves_checked += 1;
                    app.ui.focus = pick.visible;
                    app.input(Input::Confirm)?;
                    at += 1;
                } else {
                    app.reveal_text();
                    app.input(Input::Confirm)?;
                }
            }
            if let Some(expected) = route.ending.strip_prefix("terminal-") {
                if !app.vm.global.seen_labels.contains(expected) {
                    return Err(format!("terminal story segment not visited: {expected}"));
                }
            }
            if at != route.choices.len() || app.ui.page != Page::Title || !app.vm.state.ended {
                return Err(format!(
                    "APP {} did not finish normally; choices {at}/{} page {:?}",
                    route.ending,
                    route.choices.len(),
                    app.ui.page
                ));
            }
            if route.entry == "start"
                && !route.ending.starts_with("terminal-")
                && !route.ending.starts_with("coverage-")
                && !app.vm.get(&format!("persistent.{}", route.ending)).truth()
            {
                return Err(format!("APP ending flag missing {}", route.ending));
            }
            if app.vm.get("persistent.unlock_all_routes") != Value::Bool(false) {
                return Err("master unlock changed".into());
            }
            app.checkpoint(
                screens
                    .join(format!("{}-title.png", route.ending))
                    .to_str()
                    .ok_or("screenshot path")?,
            )?;
            if !app.status.is_empty() {
                errors.push(format!("{}: {}", route.ending, app.status));
            }
            outcomes.push(Outcome {
                ending: route.ending.clone(),
                texts,
                confirmations: inputs,
                choices: at,
                renders,
                save_restore_checks: saves_checked,
                resumed_choices: resume_at,
                final_page: format!("{:?}", app.ui.page),
                elapsed_seconds: clock.elapsed().as_secs_f64(),
                status: app.status.clone(),
            });
            let report = serde_json::json!({"variant":variant,"source_id":input.source_id,"scope":"real App input/advance, text layout, SDL label-boundary renders, real audio calls, all choices quick-saved/restored; motion disabled and waits/reading fast-confirmed; no human visual/listening or Vita-device claim","isolated_saves":saves,"coverage_branch_checkpoint_reuse":true,"outcomes":outcomes,"errors":errors,"rendered_labels":rendered_labels,"read_text_pcs":app.vm.global.read,"complete":outcomes.len()==expected_routes});
            fs::write(
                out.join(format!("{variant}-app-report.json")),
                serde_json::to_vec_pretty(&report).unwrap(),
            )
            .map_err(|e| e.to_string())?;
            eprintln!(
                "APP {}: FINISHED {} texts / {at} choices / {saves_checked} save-loads / {:.1}s",
                route.ending,
                texts,
                clock.elapsed().as_secs_f64()
            );
        }
        app.shutdown()?;
        if !errors.is_empty() {
            return Err(format!("APP warnings: {errors:?}"));
        }
        Ok(())
    }
}
fn main() -> Result<(), String> {
    #[cfg(feature = "media")]
    {
        actual::run()
    }
    #[cfg(not(feature = "media"))]
    {
        Err("build with --features media".into())
    }
}
