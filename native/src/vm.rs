use crate::ir::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Stage {
    pub kind: String,
    pub name: String,
    pub slots: BTreeMap<String, String>,
    pub monochrome: Option<String>,
    pub transition: String,
    pub phase: Option<String>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Audio {
    pub music: Option<String>,
    pub ambient: Option<String>,
    pub effects: Vec<String>,
    #[serde(default)]
    pub serial: u64,
    #[serde(default)]
    pub music_fade_ms: u32,
    #[serde(default)]
    pub ambient_fade_ms: u32,
    #[serde(default)]
    pub music_position: Option<f64>,
    #[serde(default)]
    pub ambient_position: Option<f64>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct RunState {
    pub pc: usize,
    pub stack: Vec<usize>,
    pub vars: BTreeMap<String, Value>,
    pub page: Vec<String>,
    pub stage: Stage,
    pub audio: Audio,
    pub label: String,
    pub pending_choice: Option<usize>,
    pub ended: bool,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Global {
    pub vars: BTreeMap<String, Value>,
    pub read: BTreeSet<usize>,
    pub seen_labels: BTreeSet<String>,
    pub seen_cgs: BTreeSet<String>,
    pub chosen: BTreeSet<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Event {
    Text(String),
    Choice(Vec<String>),
    Wait(Option<f64>),
    Stage,
    Phase,
    Audio,
    Effect(String),
    End,
}
pub struct Vm {
    pub state: RunState,
    pub global: Global,
    pub history: VecDeque<RunState>,
    pub rollback_limit: usize,
    nodes: BTreeMap<String, serde_json::Value>,
    chart_labels: BTreeMap<String, String>,
}
impl Vm {
    pub fn new(p: &Program, label: &str) -> Result<Self, String> {
        p.validate()?;
        let pc = *p
            .labels
            .get(label)
            .ok_or_else(|| format!("Unknown label {label}"))?;
        let mut vm = Self {
            state: RunState {
                pc,
                ..Default::default()
            },
            global: Global::default(),
            history: VecDeque::new(),
            rollback_limit: 64,
            chart_labels: crate::chart::label_map(&p.metadata),
            nodes: p
                .metadata
                .get("FLOWCHART_NODES")
                .and_then(|v| v.as_array())
                .map(|v| {
                    v.iter()
                        .filter_map(|n| n["id"].as_str().map(|id| (id.to_owned(), n.clone())))
                        .collect()
                })
                .unwrap_or_default(),
        };
        for (k, v) in &p.defaults {
            if k.starts_with("persistent.") {
                vm.global.vars.insert(k.clone(), v.clone());
            } else {
                vm.state.vars.insert(k.clone(), v.clone());
            }
        }
        Ok(vm)
    }
    pub fn number(&self, name: &str) -> f64 {
        self.get(name).number()
    }
    pub fn get(&self, name: &str) -> Value {
        if name.starts_with("persistent.") {
            self.global.vars.get(name)
        } else {
            self.state.vars.get(name)
        }
        .cloned()
        .unwrap_or_default()
    }
    fn set(&mut self, name: &str, value: Value) {
        if name.starts_with("persistent.") {
            self.global.vars.insert(name.into(), value);
        } else {
            self.state.vars.insert(name.into(), value);
        }
    }
    pub fn gate(&self, name: &str) -> bool {
        let master = self.get("persistent.unlock_all_routes").truth();
        let cleared = |key: &str, label: &str| {
            self.number(&format!("persistent.{key}")) > 0.0
                || self.global.seen_labels.contains(label)
        };
        match name {
            "can_enter_hisui_unlocked" | "can_enter_kohaku" => {
                master
                    || self.number("persistent.clear_hisui") > 0.0
                    || cleared("clear_hisui_true", "s412")
            }
            "can_enter_cleared_branch" => {
                master || self.number("persistent.cleared") > 0.0 || self.cleared_count() > 0
            }
            "can_enter_far_side" => {
                master
                    || self.number("persistent.clear_ark") > 0.0
                    || self.number("persistent.clear_ciel") > 0.0
                    || cleared("clear_ark_true", "s52a")
                    || cleared("clear_ciel_true", "s310")
            }
            "can_enter_ark_good" => {
                master
                    || self.number("persistent.ark_normalcleared") > 0.0
                    || cleared("clear_ark_true", "s52a")
            }
            "is_tsukishoku_unlocked" => {
                master || self.global.seen_labels.contains("eclipse") || self.cleared_count() >= 9
            }
            _ => false,
        }
    }
    pub fn cleared_count(&self) -> usize {
        (0..crate::affection::ENDINGS.len())
            .filter(|i| crate::affection::cleared(self, *i))
            .count()
    }

    pub fn eval(&self, e: &Expr) -> Result<Value, String> {
        Ok(match e {
            Expr::Literal { value } => value.clone(),
            Expr::Variable { name } => self.get(name),
            Expr::Unary { op, value } => match op.as_str() {
                "not" => Value::Bool(!self.eval(value)?.truth()),
                "neg" => Value::Number(-self.eval(value)?.number()),
                _ => return Err(format!("Unknown unary {op}")),
            },
            Expr::Binary { op, left, right } => {
                let a = self.eval(left)?;
                if op == "and" && !a.truth() {
                    return Ok(a);
                }
                if op == "or" && a.truth() {
                    return Ok(a);
                }
                let b = self.eval(right)?;
                match op.as_str() {
                    "and" | "or" => b,
                    "add" => Value::Number(a.number() + b.number()),
                    "sub" => Value::Number(a.number() - b.number()),
                    "mul" => Value::Number(a.number() * b.number()),
                    "div" => {
                        if b.number() == 0.0 {
                            return Err("Division by zero".into());
                        }
                        Value::Number(a.number() / b.number())
                    }
                    _ => return Err(format!("Unknown binary {op}")),
                }
            }
            Expr::Compare { op, left, right } => {
                let a = self.eval(left)?;
                let b = self.eval(right)?;
                Value::Bool(match op.as_str() {
                    "eq" => a == b,
                    "ne" => a != b,
                    "gt" => a.number() > b.number(),
                    "ge" => a.number() >= b.number(),
                    "lt" => a.number() < b.number(),
                    "le" => a.number() <= b.number(),
                    _ => return Err(format!("Unknown comparison {op}")),
                })
            }
            Expr::Query { name, args } => {
                let values: Vec<Value> = args
                    .iter()
                    .map(|e| self.eval(e))
                    .collect::<Result<_, _>>()?;
                match name.as_str() {
                    "max" => Value::Number(
                        values
                            .iter()
                            .map(Value::number)
                            .fold(f64::NEG_INFINITY, f64::max),
                    ),
                    "min" => Value::Number(
                        values
                            .iter()
                            .map(Value::number)
                            .fold(f64::INFINITY, f64::min),
                    ),
                    "int" => Value::Number(values.first().unwrap_or(&Value::Null).number().trunc()),
                    "get_cleared_endings_count" => Value::Number(self.cleared_count() as f64),
                    "get_flowchart_node" => {
                        let id = values.first().map(Value::text).unwrap_or_default();
                        if self.nodes.contains_key(&id) {
                            Value::Text(id)
                        } else {
                            Value::Null
                        }
                    }
                    "tsuki_format_save_name" => {
                        let id = values.first().map(Value::text).unwrap_or_default();
                        if let Some(node) = self.nodes.get(&id) {
                            if self.get("persistent.ui_lang").text() == "en" {
                                Value::Text(node["sub"].as_str().unwrap_or("").into())
                            } else {
                                Value::Text(format!(
                                    "{} · {}",
                                    node["day"].as_str().unwrap_or(""),
                                    node["title"].as_str().unwrap_or("")
                                ))
                            }
                        } else {
                            Value::Text(String::new())
                        }
                    }
                    "can_enter_hisui_unlocked"
                    | "can_enter_kohaku"
                    | "can_enter_cleared_branch"
                    | "can_enter_far_side"
                    | "can_enter_ark_good"
                    | "is_tsukishoku_unlocked" => Value::Bool(self.gate(name)),
                    _ => return Err(format!("Unknown query {name}")),
                }
            }
        })
    }
    fn snapshot(&mut self) {
        self.history.push_back(self.state.clone());
        while self.history.len() > self.rollback_limit {
            self.history.pop_front();
        }
    }
    pub fn restore(&mut self, state: RunState) {
        self.restore_with_history(state, VecDeque::new())
    }
    pub fn restore_with_history(&mut self, state: RunState, history: VecDeque<RunState>) {
        self.state = state;
        self.history = history;
        while self.history.len() > self.rollback_limit {
            self.history.pop_front();
        }
        if self.history.back() != Some(&self.state) {
            self.snapshot();
        }
    }
    pub fn rollback(&mut self) -> Result<(), String> {
        if self.history.len() < 2 {
            return Err("No earlier text".into());
        }
        self.history.pop_back();
        self.state = self.history.back().unwrap().clone();
        Ok(())
    }
    pub fn choices(&self, p: &Program) -> Result<Vec<(usize, String)>, String> {
        let id = self.state.pending_choice.ok_or("No active choice")?;
        match p.ops.get(id).map(|row| &row.op) {
            Some(Op::Choice { items }) => items
                .iter()
                .enumerate()
                .filter_map(|(i, c)| match &c.condition {
                    None => Some(Ok((i, c.caption.clone()))),
                    Some(e) => match self.eval(e) {
                        Ok(v) if v.truth() => Some(Ok((i, c.caption.clone()))),
                        Ok(_) => None,
                        Err(e) => Some(Err(e)),
                    },
                })
                .collect(),
            _ => Err("Corrupt choice state".into()),
        }
    }
    pub fn choose(&mut self, p: &Program, index: usize) -> Result<(), String> {
        let visible = self.choices(p)?;
        let (original, caption) = visible.get(index).ok_or("Choice index out of range")?;
        let id = self.state.pending_choice.unwrap();
        if let Op::Choice { items } = &p.ops[id].op {
            self.state.pc = items[*original].target;
            self.global.chosen.insert(format!("{id}:{caption}"));
        }
        self.state.pending_choice = None;
        Ok(())
    }
    pub fn run(&mut self, p: &Program) -> Result<Event, String> {
        if self.state.ended {
            return Ok(Event::End);
        }
        if self.state.pending_choice.is_some() {
            return Ok(Event::Choice(
                self.choices(p)?.into_iter().map(|(_, c)| c).collect(),
            ));
        }
        for _ in 0..20000 {
            let ins = p
                .ops
                .get(self.state.pc)
                .ok_or("Program counter out of range")?;
            let id = self.state.pc;
            self.state.pc += 1;
            match &ins.op {
                Op::Label { name } => {
                    self.state.label = name.clone();
                    self.global.seen_labels.insert(name.clone());
                    if let Some(id) = self.chart_labels.get(name).cloned() {
                        self.state
                            .vars
                            .insert("current_fc_node_id".into(), Value::Text(id.clone()));
                        if let Some(node) = self.nodes.get(&id) {
                            let chapter = if self.get("persistent.ui_lang").text() == "en" {
                                node["sub"].as_str().unwrap_or("").to_owned()
                            } else {
                                format!(
                                    "{} · {}",
                                    node["day"].as_str().unwrap_or(""),
                                    node["title"].as_str().unwrap_or("")
                                )
                            };
                            self.state
                                .vars
                                .insert("save_name".into(), Value::Text(chapter));
                        }
                    }
                }
                Op::Text { text } => {
                    self.state.page.push(text.clone());
                    self.global.read.insert(id);
                    self.snapshot();
                    return Ok(Event::Text(text.clone()));
                }
                Op::ClearPage => self.state.page.clear(),
                Op::ClearStack => self.state.stack.clear(),
                Op::Set { name, value } => {
                    let v = self.eval(value)?;
                    self.set(name, v);
                }
                Op::Call { target } => {
                    if self.state.stack.len() >= 256 {
                        return Err("Call stack limit".into());
                    }
                    self.state.stack.push(self.state.pc);
                    self.state.pc = *target;
                }
                Op::Jump { target } => self.state.pc = *target,
                Op::Return => {
                    if let Some(pc) = self.state.stack.pop() {
                        self.state.pc = pc
                    } else {
                        self.state.ended = true;
                        return Ok(Event::End);
                    }
                }
                Op::End => {
                    self.state.ended = true;
                    return Ok(Event::End);
                }
                Op::Branch { condition, target } => {
                    if !self.eval(condition)?.truth() {
                        self.state.pc = *target
                    }
                }
                Op::Choice { .. } => {
                    self.state.pending_choice = Some(id);
                    self.snapshot();
                    let options = self.choices(p)?;
                    if options.is_empty() {
                        return Err("No visible choice options".into());
                    }
                    return Ok(Event::Choice(options.into_iter().map(|(_, c)| c).collect()));
                }
                Op::Wait { seconds } => {
                    return Ok(Event::Wait(
                        seconds
                            .as_ref()
                            .map(|e| self.eval(e).map(|v| v.number()))
                            .transpose()?,
                    ))
                }
                Op::Command {
                    name,
                    args,
                    kwargs: _,
                } => {
                    let values = args
                        .iter()
                        .map(|e| self.eval(e))
                        .collect::<Result<Vec<_>, _>>()?;
                    return self
                        .command(p, name, &values)
                        .map_err(|e| format!("{}:{} {e}", ins.file, ins.line));
                }
            }
        }
        Err("Instruction budget exceeded (possible loop)".into())
    }
    fn command(&mut self, p: &Program, name: &str, a: &[Value]) -> Result<Event, String> {
        let text = |i: usize| a.get(i).unwrap_or(&Value::Null).text();
        match name {
            "tsuki_bg" | "tsuki_cg" | "tsuki_word_bg" | "tsuki_solid" => {
                self.state.stage.kind = match name {
                    "tsuki_bg" => "bg",
                    "tsuki_cg" => "cg",
                    "tsuki_word_bg" => "word",
                    _ => "solid",
                }
                .into();
                self.state.stage.name = text(0);
                self.state.stage.slots.clear();
                self.state.stage.phase = None;
                self.state.stage.transition = if a.len() > 1 {
                    text(1)
                } else {
                    "crossfade_mid".into()
                };
                if name == "tsuki_cg" || text(0).starts_with("cmo_") {
                    self.global.seen_cgs.insert(text(0));
                }
                Ok(Event::Stage)
            }
            "tsuki_ld" => {
                if !["l", "c", "r"].contains(&text(0).as_str()) {
                    return Err("Invalid tachi slot".into());
                }
                self.state.stage.slots.insert(text(0), text(1));
                self.state.stage.transition = a
                    .get(2)
                    .map(Value::text)
                    .unwrap_or_else(|| "crossfade_fst".into());
                Ok(Event::Stage)
            }
            "tsuki_cl" => {
                if text(0) == "a" {
                    self.state.stage.slots.clear()
                } else {
                    self.state.stage.slots.remove(&text(0));
                }
                self.state.stage.transition = a
                    .get(1)
                    .map(Value::text)
                    .unwrap_or_else(|| "crossfade_fst".into());
                Ok(Event::Stage)
            }
            "tsuki_monocro" => {
                self.state.stage.monochrome = if matches!(a.first(), Some(Value::Null)) {
                    None
                } else {
                    Some(text(0))
                };
                self.state.stage.transition = a
                    .get(1)
                    .map(Value::text)
                    .unwrap_or_else(|| "crossfade_fst".into());
                Ok(Event::Stage)
            }
            "tsuki_clear_stage" => {
                self.state.stage = Stage::default();
                Ok(Event::Stage)
            }
            "tsuki_reset_run_state" => {
                for (k, v) in &p.defaults {
                    if !k.starts_with("persistent.") {
                        self.state.vars.insert(k.clone(), v.clone());
                    }
                }
                self.state.stage.transition.clear();
                Ok(Event::Stage)
            }
            "tsuki_play_bgm" => {
                self.state.audio.music = Some(text(0));
                self.state.audio.music_fade_ms =
                    crate::audio::fade_ms(a.get(1).map(Value::number).unwrap_or(1.2))?;
                self.state.audio.music_position = None;
                Ok(Event::Audio)
            }
            "tsuki_play_ambient" => {
                self.state.audio.ambient = Some(text(0));
                self.state.audio.ambient_fade_ms =
                    crate::audio::fade_ms(a.get(1).map(Value::number).unwrap_or(0.5))?;
                self.state.audio.ambient_position = None;
                Ok(Event::Audio)
            }
            "tsuki_play_se" => {
                self.state.audio.serial += 1;
                self.state.audio.effects.push(text(0));
                if self.state.audio.effects.len() > 4 {
                    self.state.audio.effects.remove(0);
                }
                Ok(Event::Audio)
            }
            "stop_music" => {
                self.state.audio.music_fade_ms = crate::audio::fade_ms(a[0].number())?;
                self.state.audio.music_position = None;
                self.state.audio.music = None;
                Ok(Event::Audio)
            }
            "stop_ambient" => {
                self.state.audio.ambient_fade_ms = crate::audio::fade_ms(a[0].number())?;
                self.state.audio.ambient_position = None;
                self.state.audio.ambient = None;
                Ok(Event::Audio)
            }
            "tsuki_stop_wave" => {
                let fade = crate::audio::fade_ms(a.first().map(Value::number).unwrap_or(0.5))?;
                self.state.audio.ambient_fade_ms = fade;
                self.state.audio.ambient_position = None;
                if self
                    .state
                    .audio
                    .music
                    .as_ref()
                    .is_some_and(|s| s.starts_with("se_"))
                {
                    self.state.audio.music = None;
                    self.state.audio.music_position = None;
                    self.state.audio.music_fade_ms = fade;
                }
                self.state.audio.ambient = None;
                self.state.audio.effects.clear();
                Ok(Event::Audio)
            }
            "tsuki_stop_sfx" => {
                self.state.audio.effects.clear();
                Ok(Event::Audio)
            }
            "native_phase_hide" => {
                self.state.stage.phase = None;
                self.state.stage.transition.clear();
                Ok(Event::Stage)
            }
            "native_phase_show" => {
                let side = text(0);
                if !matches!(side.as_str(), "left" | "right") {
                    return Err(format!("Unknown chapter card side {side}"));
                }
                let stage = &mut self.state.stage;
                stage.phase = Some(side.clone());
                stage.slots.clear();
                stage.transition = if side == "left" {
                    "lcartain_fst"
                } else {
                    "rcartain_fst"
                }
                .into();
                self.state.stage.kind = self.get("phase_bg_kind").text();
                self.state.stage.name = self.get("phase_bg").text();
                Ok(Event::Phase)
            }
            "tsuki_flash" | "tsuki_cinematic_pulse" | "hpunch" | "vpunch" => {
                Ok(Event::Effect(format!("{name}:{}", text(0))))
            }
            _ => Err(format!("Unsupported command {name}")),
        }
    }
}
