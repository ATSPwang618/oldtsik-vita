//! Complete choice-state exploration of the real VM; no chart presets or master unlock.
//! Audit output is private local validation evidence, not redistributable game data.
use blueglass_native::{
    affection::ENDINGS,
    ir::{Expr, Op, Program, Value},
    story_overlay,
    vm::{Event, Global, RunState, Vm},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque},
    fs,
    path::PathBuf,
    time::Instant,
};

#[derive(Clone, Hash, PartialEq, Eq)]
struct Location {
    pc: usize,
    stack: Vec<usize>,
}
struct Flow {
    loc: Location,
    next: Vec<usize>,
    read: u128,
    kill: u128,
    live: u128,
}
fn expr_names(e: &Expr, names: &mut BTreeSet<String>) {
    match e {
        Expr::Variable { name } => {
            names.insert(name.clone());
        }
        Expr::Unary { value, .. } => expr_names(value, names),
        Expr::Binary { left, right, .. } | Expr::Compare { left, right, .. } => {
            expr_names(left, names);
            expr_names(right, names);
        }
        Expr::Query { name, args } => {
            for a in args {
                expr_names(a, names);
            }
            if name.starts_with("can_enter_")
                || name == "is_tsukishoku_unlocked"
                || name == "get_cleared_endings_count"
            {
                for k in [
                    "persistent.unlock_all_routes",
                    "persistent.clear_hisui",
                    "persistent.cleared",
                    "persistent.clear_ark",
                    "persistent.clear_ciel",
                    "persistent.ark_normalcleared",
                    "@seen:s52a",
                    "@seen:s310",
                    "@seen:s412",
                ] {
                    names.insert(k.into());
                }
                for e in ENDINGS {
                    names.insert(format!("persistent.{}", e.flag));
                    names.insert(format!("@seen:{}", e.label));
                }
                names.insert("@seen:eclipse".into());
            }
            if name == "tsuki_format_save_name" {
                names.insert("persistent.ui_lang".into());
            }
        }
        _ => {}
    }
}
fn reads_kills(op: &Op, p: &Program) -> (BTreeSet<String>, BTreeSet<String>) {
    let (mut r, mut k) = (BTreeSet::new(), BTreeSet::new());
    match op {
        Op::Set { name, value } => {
            k.insert(name.clone());
            expr_names(value, &mut r);
        }
        Op::Branch { condition, .. } => expr_names(condition, &mut r),
        Op::Choice { items } => {
            for c in items {
                if let Some(e) = &c.condition {
                    expr_names(e, &mut r);
                }
            }
        }
        Op::Wait { seconds: Some(e) } => expr_names(e, &mut r),
        Op::Command { name, args, kwargs } => {
            for e in args.iter().chain(kwargs.values()) {
                expr_names(e, &mut r);
            }
            if name == "tsuki_reset_run_state" {
                k.extend(
                    p.defaults
                        .keys()
                        .filter(|s| !s.starts_with("persistent."))
                        .cloned(),
                );
            }
            if name == "native_phase_show" {
                for v in [
                    "phase_bg",
                    "phase_bg_kind",
                    "phase_title_a",
                    "phase_title_b",
                ] {
                    r.insert(v.into());
                }
            }
        }
        Op::Label { name } => {
            k.insert(format!("@seen:{name}"));
        }
        _ => {}
    }
    (r, k)
}
type FlowGraph = (Vec<Flow>, HashMap<Location, usize>, Vec<String>);
fn flow_graph(p: &Program, entries: &[&str]) -> Result<FlowGraph, String> {
    let mut all = BTreeSet::new();
    for row in &p.ops {
        let (r, k) = reads_kills(&row.op, p);
        all.extend(r);
        all.extend(k.into_iter().filter(|k| {
            !k.starts_with("@seen:")
                || ["@seen:s52a", "@seen:s310", "@seen:s412"].contains(&k.as_str())
        }));
    }
    let names: Vec<_> = all
        .into_iter()
        .filter(|n| {
            !n.starts_with("@seen:")
                || ENDINGS.iter().any(|e| *n == format!("@seen:{}", e.label))
                || n == "@seen:eclipse"
        })
        .collect();
    if names.len() > 128 {
        return Err(format!("{} live variables exceed audit mask", names.len()));
    }
    let mask = |set: BTreeSet<String>| -> u128 {
        names
            .iter()
            .enumerate()
            .filter(|(_, n)| set.contains(*n))
            .fold(0, |a, (i, _)| a | 1u128 << i)
    };
    let (mut graph, mut index) = (Vec::<Flow>::new(), HashMap::new());
    fn add(loc: Location, g: &mut Vec<Flow>, idx: &mut HashMap<Location, usize>) -> usize {
        if let Some(id) = idx.get(&loc) {
            return *id;
        }
        let id = g.len();
        idx.insert(loc.clone(), id);
        g.push(Flow {
            loc,
            next: vec![],
            read: 0,
            kill: 0,
            live: 0,
        });
        id
    }
    for entry in entries {
        add(
            Location {
                pc: *p.labels.get(*entry).ok_or("missing entry")?,
                stack: vec![],
            },
            &mut graph,
            &mut index,
        );
    }
    let mut cursor = 0;
    while cursor < graph.len() {
        if graph.len() > 1_000_000 {
            return Err("static call-state limit exceeded".into());
        }
        let l = graph[cursor].loc.clone();
        let op = &p.ops.get(l.pc).ok_or("static pc range")?.op;
        let (r, k) = reads_kills(op, p);
        graph[cursor].read = mask(r);
        graph[cursor].kill = mask(k);
        let mut targets = vec![];
        let mut base = l.clone();
        base.pc += 1;
        match op {
            Op::End => {}
            Op::Return => {
                if let Some(ret) = base.stack.pop() {
                    base.pc = ret;
                    targets.push(base);
                }
            }
            Op::Call { target } => {
                if base.stack.len() >= 256 {
                    return Err("static call depth".into());
                }
                base.stack.push(base.pc);
                base.pc = *target;
                targets.push(base);
            }
            Op::Jump { target } => {
                base.pc = *target;
                targets.push(base);
            }
            Op::Branch { target, .. } => {
                targets.push(base.clone());
                base.pc = *target;
                targets.push(base);
            }
            Op::Choice { items } => {
                for c in items {
                    let mut loc = base.clone();
                    loc.pc = c.target;
                    targets.push(loc);
                }
            }
            Op::ClearStack => {
                base.stack.clear();
                targets.push(base);
            }
            _ => targets.push(base),
        }
        for t in targets {
            let id = add(t, &mut graph, &mut index);
            graph[cursor].next.push(id);
        }
        cursor += 1;
    }
    let mut previous = vec![vec![]; graph.len()];
    for (i, n) in graph.iter().enumerate() {
        for &to in &n.next {
            previous[to].push(i);
        }
    }
    let mut queue: VecDeque<_> = (0..graph.len()).collect();
    let mut queued = vec![true; graph.len()];
    while let Some(id) = queue.pop_front() {
        queued[id] = false;
        let live = graph[id].read
            | graph[id].next.iter().fold(0, |v, &n| v | graph[n].live) & !graph[id].kill;
        if graph[id].live != live {
            graph[id].live = live;
            for &n in &previous[id] {
                if !queued[n] {
                    queue.push_back(n);
                    queued[n] = true;
                }
            }
        }
    }
    Ok((graph, index, names))
}
#[derive(Clone, Serialize, Deserialize)]
struct Pick {
    pc: usize,
    visible: usize,
    original: usize,
    label: String,
    caption: String,
}
#[derive(Clone, Serialize)]
struct Trace {
    parent: Option<usize>,
    pick: Option<Pick>,
}
fn path(trace: usize, arena: &[Trace]) -> Vec<Pick> {
    let mut at = Some(trace);
    let mut out = vec![];
    while let Some(i) = at {
        if let Some(p) = &arena[i].pick {
            out.push(p.clone());
        }
        at = arena[i].parent;
    }
    out.reverse();
    out
}
#[derive(Clone)]
struct Job {
    state: RunState,
    global: Global,
    trace: usize,
    last: String,
}
#[derive(Serialize)]
struct Witness {
    entry: String,
    ending_flags: Vec<String>,
    last_label: String,
    choices: Vec<Pick>,
    texts: usize,
    events: usize,
}
#[derive(Default)]
struct Coverage {
    text: BTreeSet<usize>,
    labels: BTreeSet<String>,
    choices: BTreeSet<(usize, usize)>,
    events: usize,
    terminals: usize,
    merged: usize,
    states: usize,
    errors: Vec<String>,
    witnesses: Vec<Witness>,
    label_paths: BTreeMap<String, Vec<Pick>>,
}
fn state_key(vm: &Vm, flow: &Flow, names: &[String]) -> Result<Vec<u8>, String> {
    let values: Vec<_> = names
        .iter()
        .enumerate()
        .filter(|(i, _)| flow.live & (1u128 << i) != 0)
        .map(|(_, n)| {
            if let Some(label) = n.strip_prefix("@seen:") {
                Value::Bool(vm.global.seen_labels.contains(label))
            } else {
                vm.get(n)
            }
        })
        .collect();
    serde_json::to_vec(&(vm.state.pc, &vm.state.stack, values)).map_err(|e| e.to_string())
}
fn explore(
    p: &Program,
    entry: &str,
    baseline: &Global,
    graph: &[Flow],
    index: &HashMap<Location, usize>,
    names: &[String],
    cov: &mut Coverage,
) -> Result<(), String> {
    let mut vm = Vm::new(p, entry)?;
    vm.rollback_limit = 0;
    vm.global = baseline.clone();
    let mut arena = vec![Trace {
        parent: None,
        pick: None,
    }];
    let mut jobs = vec![Job {
        state: vm.state.clone(),
        global: vm.global.clone(),
        trace: 0,
        last: entry.into(),
    }];
    let mut seen = HashSet::new();
    let mut outcome_seen = HashSet::new();
    let clock = Instant::now();
    let initial_flags: BTreeSet<_> = ENDINGS
        .iter()
        .filter(|e| vm.get(&format!("persistent.{}", e.flag)).truth())
        .map(|e| e.flag)
        .collect();
    let mut local_text_traces = BTreeMap::new();
    let capture_prefixes = entry == "start" && initial_flags.len() == 9;
    let mut local_states = 0;
    let mut logged = 0;
    while let Some(job) = jobs.pop() {
        vm.state = job.state;
        vm.global = job.global;
        vm.history.clear();
        let mut last = job.last;
        let mut events = 0;
        let mut texts = 0;
        loop {
            events += 1;
            cov.events += 1;
            if events > 150_000 {
                return Err(format!("per-segment event limit at {}", vm.state.label));
            }
            let result = vm.run(p);
            if capture_prefixes {
                for &pc in &vm.global.read {
                    local_text_traces.entry(pc).or_insert(job.trace);
                }
            }
            cov.text.extend(vm.global.read.iter().copied());
            for label in &vm.global.seen_labels {
                if cov.labels.insert(label.clone()) {
                    cov.label_paths
                        .insert(label.clone(), path(job.trace, &arena));
                }
            }
            vm.global.read.clear();
            vm.global
                .seen_labels
                .retain(|s| ENDINGS.iter().any(|e| e.label == s) || s == "eclipse");
            if !matches!(vm.state.label.as_str(), "endofplay" | "ending") {
                last = vm.state.label.clone();
            }
            match result {
                Err(e) => {
                    cov.errors.push(format!(
                        "entry={entry}, pc={}, label={}, path={}: {e}",
                        vm.state.pc,
                        vm.state.label,
                        serde_json::to_string(&path(job.trace, &arena)).unwrap()
                    ));
                    break;
                }
                Ok(Event::Text(ref t)) => {
                    texts += 1;
                    if let Err(e) = blueglass_native::text::parse(t) {
                        cov.errors.push(format!("text at {}: {e}", vm.state.pc - 1));
                    }
                }
                Ok(Event::Wait(Some(s))) if !s.is_finite() || s < 0.0 => {
                    cov.errors.push(format!("invalid wait {s}"));
                }
                Ok(Event::Choice(_)) => {
                    let pc = vm.state.pending_choice.ok_or("choice missing PC")?;
                    let loc = Location {
                        pc,
                        stack: vm.state.stack.clone(),
                    };
                    let f = &graph[*index
                        .get(&loc)
                        .ok_or_else(|| format!("no static choice location {pc}"))?];
                    let key = state_key(&vm, f, names)?;
                    if !seen.insert(key) {
                        cov.merged += 1;
                        break;
                    }
                    local_states += 1;
                    cov.states += 1;
                    if local_states > 250_000 {
                        return Err("choice-state limit (not complete)".into());
                    }
                    let choices = vm.choices(p)?;
                    let checkpoint = vm.state.clone();
                    let global = vm.global.clone();
                    for (visible, (original, caption)) in choices.into_iter().enumerate().rev() {
                        cov.choices.insert((pc, original));
                        vm.state = checkpoint.clone();
                        vm.global = global.clone();
                        vm.history.clear();
                        vm.choose(p, visible)?;
                        let trace = arena.len();
                        arena.push(Trace {
                            parent: Some(job.trace),
                            pick: Some(Pick {
                                pc,
                                visible,
                                original,
                                label: checkpoint.label.clone(),
                                caption,
                            }),
                        });
                        jobs.push(Job {
                            state: vm.state.clone(),
                            global: vm.global.clone(),
                            trace,
                            last: last.clone(),
                        });
                    }
                    break;
                }
                Ok(Event::End) => {
                    cov.terminals += 1;
                    let flags: Vec<_> = ENDINGS
                        .iter()
                        .filter(|e| {
                            !initial_flags.contains(e.flag)
                                && vm.get(&format!("persistent.{}", e.flag)).truth()
                        })
                        .map(|e| e.flag.to_string())
                        .collect();
                    let signature = (last.clone(), flags.clone());
                    if outcome_seen.insert(signature) {
                        cov.witnesses.push(Witness {
                            entry: entry.into(),
                            ending_flags: flags,
                            last_label: last,
                            choices: path(job.trace, &arena),
                            texts,
                            events,
                        });
                    }
                    break;
                }
                _ => {}
            }
        }
        if local_states >= logged + 500 {
            logged = local_states;
            eprintln!(
                "{entry}: {local_states} choice states, {} queued, {} text PCs, {:.1}s",
                jobs.len(),
                cov.text.len(),
                clock.elapsed().as_secs_f64()
            );
        }
    }
    if capture_prefixes {
        let evidence = serde_json::json!({"source_id":p.source_id,"text_traces":local_text_traces,"arena":arena});
        fs::write(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("validation/full-routes/final-prefixes.json"),
            serde_json::to_vec(&evidence).unwrap(),
        )
        .map_err(|e| e.to_string())?;
    }
    eprintln!(
        "{entry}: exhausted {local_states} choice states; {} text PCs; {:.1}s",
        cov.text.len(),
        clock.elapsed().as_secs_f64()
    );
    Ok(())
}
#[derive(Serialize)]
struct Replay {
    ending: String,
    entry: String,
    choices: Vec<Pick>,
    texts: usize,
    events: usize,
    last_label: String,
    earned: Vec<String>,
}
fn replay(
    p: &Program,
    entry: &str,
    steps: &[Pick],
    global: &Global,
    expected: Option<&str>,
) -> Result<(Replay, Global), String> {
    let mut vm = Vm::new(p, entry)?;
    vm.global = global.clone();
    vm.rollback_limit = 0;
    let (mut at, mut texts, mut events) = (0, 0, 0);
    loop {
        events += 1;
        if events > 200_000 {
            return Err("replay event limit".into());
        }
        match vm.run(p)? {
            Event::Text(t) => {
                texts += 1;
                blueglass_native::text::parse(&t)?;
            }
            Event::Choice(_) => {
                let pick = steps.get(at).ok_or_else(|| {
                    format!(
                        "replay needs another choice at {} after {at}",
                        vm.state.label
                    )
                })?;
                if vm.state.pending_choice != Some(pick.pc) {
                    return Err(format!("replay choice PC mismatch at {at}"));
                }
                let options = vm.choices(p)?;
                if options.get(pick.visible).map(|x| x.0) != Some(pick.original) {
                    return Err("replay visible choices changed".into());
                }
                vm.choose(p, pick.visible)?;
                at += 1;
            }
            Event::End => break,
            _ => {}
        }
    }
    if at != steps.len() {
        return Err("replay unused choices".into());
    }
    if let Some(flag) = expected {
        if !vm.get(&format!("persistent.{flag}")).truth() {
            return Err(format!("ending flag not earned {flag}"));
        }
    }
    let earned = ENDINGS
        .iter()
        .filter(|e| {
            vm.get(&format!("persistent.{}", e.flag)).number()
                > global
                    .vars
                    .get(&format!("persistent.{}", e.flag))
                    .unwrap_or(&Value::Null)
                    .number()
        })
        .map(|e| e.flag.to_string())
        .collect();
    Ok((
        Replay {
            ending: expected.unwrap_or(entry).into(),
            entry: entry.into(),
            choices: steps.to_vec(),
            texts,
            events,
            last_label: vm.state.label.clone(),
            earned,
        },
        vm.global,
    ))
}
fn main() -> Result<(), String> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let data = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or(root.join("local-data"));
    let out = root.join("validation/full-routes");
    fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let mut p = Program::load(&data.join("story.json"))?;
    let applied = story_overlay::apply_local(&mut p, &data)?;
    eprintln!(
        "Loaded {} ops, {} prose replacements; building static call graph",
        p.ops.len(),
        applied.dialogue_count
    );
    let (graph, index, names) = flow_graph(&p, &["start", "eclipse"])?;
    eprintln!(
        "{} static call locations; {} variables",
        graph.len(),
        names.len()
    );
    let mut global = Vm::new(&p, "start")?.global;
    let mut cov = Coverage::default();
    let mut campaign = vec![];
    let mut phases = vec![];
    for phase in 0..10 {
        let before = campaign.len();
        let w = cov.witnesses.len();
        explore(&p, "start", &global, &graph, &index, &names, &mut cov)?;
        let mut earned = BTreeSet::new();
        'select: for i in w..cov.witnesses.len() {
            for flag in &cov.witnesses[i].ending_flags {
                if campaign.iter().any(|r: &Replay| r.ending == *flag)
                    || !earned.insert(flag.clone())
                {
                    continue;
                }
                let (report, next) =
                    replay(&p, "start", &cov.witnesses[i].choices, &global, Some(flag))?;
                eprintln!(
                    "Earned {flag} from start: {} texts, {} choices",
                    report.texts,
                    report.choices.len()
                );
                global = next;
                campaign.push(report);
                break 'select;
            }
        }
        phases.push(serde_json::json!({"phase":phase,"new_endings":campaign.len()-before,"cumulative_endings":campaign.len(),"master_unlock":global.vars.get("persistent.unlock_all_routes")}));
        if campaign.len() == 9 || campaign.len() == before {
            break;
        }
    }
    let mut eclipse = Vm::new(&p, "eclipse")?;
    eclipse.global = global.clone();
    let eclipse_unlocked = eclipse.gate("is_tsukishoku_unlocked");
    if eclipse_unlocked {
        explore(&p, "eclipse", &global, &graph, &index, &names, &mut cov)?;
        let (report, _) = replay(&p, "eclipse", &[], &global, None)?;
        campaign.push(report);
    }
    // Exhaust the fully earned campaign state too; retain concrete witnesses for
    // every distinct terminal story segment, including bad endings/classrooms.
    let final_begin = cov.witnesses.len();
    explore(&p, "start", &global, &graph, &index, &names, &mut cov)?;
    let mut supplemental = Vec::new();
    for witness in &cov.witnesses[final_begin..] {
        let (mut verified, _) = replay(&p, "start", &witness.choices, &global, None)?;
        verified.ending = format!("terminal-{}", witness.last_label);
        verified.last_label = witness.last_label.clone();
        supplemental.push(verified);
    }
    let all_text: BTreeSet<_> = p
        .ops
        .iter()
        .enumerate()
        .filter_map(|(i, x)| matches!(x.op, Op::Text { .. }).then_some(i))
        .collect();
    let reachable_ops: BTreeSet<_> = graph.iter().map(|f| f.loc.pc).collect();
    let unreachable_text: Vec<_> = all_text.difference(&reachable_ops).copied().collect();
    let reachable_missing: Vec<_> = all_text
        .intersection(&reachable_ops)
        .filter(|i| !cov.text.contains(i))
        .copied()
        .collect();
    let missing_text: Vec<_> = all_text
        .difference(&cov.text)
        .map(|&i| serde_json::json!({"pc":i,"file":p.ops[i].file,"line":p.ops[i].line}))
        .collect();
    let missing_labels: Vec<_> = p
        .labels
        .keys()
        .filter(|n| !cov.labels.contains(*n))
        .cloned()
        .collect();
    let all_options: BTreeSet<_> = p
        .ops
        .iter()
        .enumerate()
        .flat_map(|(i, x)| {
            if let Op::Choice { items } = &x.op {
                (0..items.len()).map(|j| (i, j)).collect()
            } else {
                vec![]
            }
        })
        .collect();
    let missing_options: Vec<_> = all_options.difference(&cov.choices).copied().collect();
    let mut menu_entries = vec!["start", "eclipse"];
    for node in p.metadata["FLOWCHART_NODES"]
        .as_array()
        .ok_or("missing chart metadata")?
    {
        if let Some(label) = node["branch_label"].as_str() {
            if !menu_entries.contains(&label) {
                menu_entries.push(label);
            }
        }
    }
    let (menu_graph, _, _) = flow_graph(&p, &menu_entries)?;
    let menu_reachable: BTreeSet<_> = menu_graph.iter().map(|f| f.loc.pc).collect();
    let no_menu_entry_text: Vec<_> = all_text.difference(&menu_reachable).copied().collect();
    // Probe retained, unreferenced prose without pretending a player can enter it.
    let mut orphan_vm = Vm::new(&p, "s415")?;
    orphan_vm.rollback_limit = 0;
    let mut orphan_events = 0;
    loop {
        orphan_events += 1;
        if orphan_events > 10000 {
            return Err("orphan probe budget".into());
        }
        match orphan_vm.run(&p)? {
            Event::Text(t) => {
                blueglass_native::text::parse(&t)?;
            }
            Event::Choice(_) => return Err("orphan probe unexpectedly needs choices".into()),
            Event::End => break,
            _ => {}
        }
    }
    let orphan_probe = serde_json::json!({"entry":"s415","entry_injected":true,"scope":"diagnostic only; not a player-reachable route or earned ending","texts":orphan_vm.global.read.len(),"events":orphan_events,"ended":orphan_vm.state.ended});
    let report = serde_json::json!({"source_id":p.source_id,"all_menu_entries":menu_entries,"no_menu_entry_text_pcs":no_menu_entry_text,"orphan_probe":orphan_probe,"scope":"actual Rust VM full choice-state exploration and deterministic ending replay; not yet SDL/Vita gameplay validation","master_unlock_injected":false,"chapter_presets_injected":false,"overlay_prose":applied.dialogue_count,"overlay_choices":applied.caption_count(),"static_locations":graph.len(),"liveness_variables":names,"phases":phases,"campaign":campaign,"supplemental":supplemental,"eclipse_unlocked":eclipse_unlocked,"choice_states":cov.states,"merged_states":cov.merged,"terminal_states":cov.terminals,"vm_events":cov.events,"text_coverage":{"covered":cov.text.len(),"total":all_text.len(),"missing":missing_text,"statically_unreachable":unreachable_text,"reachable_missing":reachable_missing},"label_coverage":{"covered":cov.labels.len(),"total":p.labels.len(),"missing":missing_labels},"choice_coverage":{"covered":cov.choices.len(),"total":all_options.len(),"missing":missing_options},"failures":cov.errors,"terminal_witnesses":cov.witnesses,"label_choice_prefixes":cov.label_paths});
    fs::write(
        out.join("vm-report.json"),
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .map_err(|e| e.to_string())?;
    eprintln!(
        "Report: {} texts / {}, {} ending campaigns, {} failures",
        cov.text.len(),
        all_text.len(),
        report["campaign"].as_array().unwrap().len(),
        cov.errors.len()
    );
    if !cov.errors.is_empty() {
        return Err("VM failures; inspect full-routes/vm-report.json".into());
    }
    if !report["text_coverage"]["reachable_missing"]
        .as_array()
        .unwrap()
        .is_empty()
    {
        return Err("Reachable story text remains untested".into());
    }
    if report["campaign"].as_array().unwrap().len() != 10 {
        return Err("Not all nine endings plus Eclipse reached".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn program() -> Program {
        serde_json::from_value(serde_json::json!({"version":1,"source_id":"audit-fixture","labels":{"start":0,"eclipse":8},"defaults":{"score":0,"unused":0},"metadata":{},"ops":[
   {"file":"fixture","line":1,"op":{"kind":"label","name":"start"}},
   {"file":"fixture","line":2,"op":{"kind":"choice","items":[{"caption":"A","target":2,"condition":null},{"caption":"B","target":4,"condition":null}]}},
   {"file":"fixture","line":3,"op":{"kind":"set","name":"score","value":{"kind":"literal","value":1}}},
   {"file":"fixture","line":4,"op":{"kind":"jump","target":5}},
   {"file":"fixture","line":5,"op":{"kind":"set","name":"score","value":{"kind":"literal","value":2}}},
   {"file":"fixture","line":6,"op":{"kind":"call","target":9}},
   {"file":"fixture","line":7,"op":{"kind":"branch","condition":{"kind":"compare","op":"eq","left":{"kind":"variable","name":"score"},"right":{"kind":"literal","value":1}},"target":8}},
   {"file":"fixture","line":8,"op":{"kind":"end"}},
   {"file":"fixture","line":9,"op":{"kind":"end"}},
   {"file":"fixture","line":10,"op":{"kind":"label","name":"callee"}},
   {"file":"fixture","line":11,"op":{"kind":"choice","items":[{"caption":"continue","target":11,"condition":null}]}},
   {"file":"fixture","line":12,"op":{"kind":"return"}}
  ]})).unwrap()
    }
    #[test]
    fn future_caller_reads_prevent_callee_choice_state_merge() {
        let p = program();
        let (g, idx, n) = flow_graph(&p, &["start"]).unwrap();
        let loc = Location {
            pc: 10,
            stack: vec![6],
        };
        let f = &g[idx[&loc]];
        let mut vm = Vm::new(&p, "start").unwrap();
        vm.state.pc = 11;
        vm.state.stack = loc.stack;
        vm.state.vars.insert("score".into(), Value::Number(1.));
        let a = state_key(&vm, f, &n).unwrap();
        vm.state.vars.insert("score".into(), Value::Number(2.));
        let b = state_key(&vm, f, &n).unwrap();
        assert_ne!(a, b, "return-to-caller score read must remain live");
        vm.state.vars.insert("unused".into(), Value::Number(999.));
        assert_eq!(b, state_key(&vm, f, &n).unwrap(), "dead vars may merge");
    }
    #[test]
    fn assignment_kills_earlier_value_but_not_later_read() {
        let p = program();
        let (g, idx, n) = flow_graph(&p, &["start"]).unwrap();
        let bit = 1u128 << n.iter().position(|n| n == "score").unwrap();
        assert_eq!(
            g[idx[&Location {
                pc: 1,
                stack: vec![]
            }]]
                .live
                & bit,
            0,
            "both branches replace score before reading"
        );
        assert_ne!(
            g[idx[&Location {
                pc: 6,
                stack: vec![]
            }]]
                .live
                & bit,
            0
        );
    }
    #[test]
    fn gates_include_legacy_seen_ending_fallbacks() {
        let mut names = BTreeSet::new();
        expr_names(
            &Expr::Query {
                name: "get_cleared_endings_count".into(),
                args: vec![],
            },
            &mut names,
        );
        for e in ENDINGS {
            assert!(names.contains(&format!("@seen:{}", e.label)));
            assert!(names.contains(&format!("persistent.{}", e.flag)));
        }
    }
}
