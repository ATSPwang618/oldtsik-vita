use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Value {
    Bool(bool),
    Number(f64),
    Text(String),
    #[default]
    Null,
}
impl Value {
    pub fn number(&self) -> f64 {
        match self {
            Self::Number(n) => *n,
            Self::Bool(true) => 1.0,
            Self::Bool(false) => 0.0,
            _ => 0.0,
        }
    }
    pub fn truth(&self) -> bool {
        match self {
            Self::Bool(b) => *b,
            Self::Number(n) => *n != 0.0,
            Self::Text(s) => !s.is_empty(),
            Self::Null => false,
        }
    }
    pub fn text(&self) -> String {
        match self {
            Self::Text(s) => s.clone(),
            Self::Number(n) => n.to_string(),
            Self::Bool(b) => b.to_string(),
            Self::Null => String::new(),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Expr {
    Literal {
        value: Value,
    },
    Variable {
        name: String,
    },
    Unary {
        op: String,
        value: Box<Expr>,
    },
    Binary {
        op: String,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Compare {
        op: String,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Query {
        name: String,
        args: Vec<Expr>,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Choice {
    pub caption: String,
    pub target: usize,
    pub condition: Option<Expr>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Op {
    Label {
        name: String,
    },
    Text {
        text: String,
    },
    ClearPage,
    Set {
        name: String,
        value: Expr,
    },
    Command {
        name: String,
        args: Vec<Expr>,
        kwargs: BTreeMap<String, Expr>,
    },
    Call {
        target: usize,
    },
    Jump {
        target: usize,
    },
    Branch {
        condition: Expr,
        target: usize,
    },
    Choice {
        items: Vec<Choice>,
    },
    Wait {
        seconds: Option<Expr>,
    },
    ClearStack,
    Return,
    End,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Instruction {
    pub file: String,
    pub line: usize,
    pub op: Op,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Program {
    pub version: u32,
    pub source_id: String,
    pub labels: BTreeMap<String, usize>,
    pub defaults: BTreeMap<String, Value>,
    pub ops: Vec<Instruction>,
    pub metadata: serde_json::Value,
}
impl Program {
    pub fn load(path: &std::path::Path) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        Self::from_bytes(&bytes)
    }
    pub(crate) fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let p: Self = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        p.validate()?;
        Ok(p)
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 || self.ops.is_empty() {
            return Err("Unsupported/empty program".into());
        }
        for (id, ins) in self.ops.iter().enumerate() {
            match &ins.op {
                Op::Set { value, .. }
                | Op::Branch {
                    condition: value, ..
                } => value.validate()?,
                Op::Wait {
                    seconds: Some(value),
                } => value.validate()?,
                Op::Command { name, args, kwargs } => {
                    if !COMMANDS.contains(&name.as_str()) || !kwargs.is_empty() {
                        return Err(format!("Unsupported IR command {name}"));
                    }
                    let (minimum, maximum, transition_index) = match name.as_str() {
                        "tsuki_bg" | "tsuki_cg" | "tsuki_word_bg" | "tsuki_solid" => {
                            (1, 2, Some(1))
                        }
                        "tsuki_ld" => (2, 3, Some(2)),
                        "tsuki_cl" | "tsuki_monocro" => (1, 2, Some(1)),
                        "tsuki_play_bgm" | "tsuki_play_ambient" => (1, 2, None),
                        "tsuki_stop_wave" => (0, 1, None),
                        "tsuki_play_se"
                        | "stop_music"
                        | "stop_ambient"
                        | "native_phase_show"
                        | "tsuki_flash"
                        | "tsuki_cinematic_pulse" => (1, 1, None),
                        _ => (0, 0, None),
                    };
                    if !(minimum..=maximum).contains(&args.len()) {
                        return Err(format!(
                            "Invalid argument count for {name} at {}:{}",
                            ins.file, ins.line
                        ));
                    }
                    for arg in args {
                        arg.validate()?;
                    }
                    if let Some(Expr::Literal {
                        value: Value::Text(transition),
                    }) = transition_index.and_then(|i| args.get(i))
                    {
                        crate::transition::Transition::parse(transition)?;
                    }
                    let audio_fade = match name.as_str() {
                        "tsuki_play_bgm" | "tsuki_play_ambient" => args.get(1),
                        "stop_music" | "stop_ambient" | "tsuki_stop_wave" => args.first(),
                        _ => None,
                    };
                    if let Some(Expr::Literal {
                        value: Value::Number(seconds),
                    }) = audio_fade
                    {
                        crate::audio::fade_ms(*seconds)?;
                    }
                    if name == "tsuki_ld" || name == "tsuki_cl" {
                        if let Some(Expr::Literal {
                            value: Value::Text(slot),
                        }) = args.first()
                        {
                            let allowed = if name == "tsuki_cl" {
                                &["l", "c", "r", "a"][..]
                            } else {
                                &["l", "c", "r"][..]
                            };
                            if !allowed.contains(&slot.as_str()) {
                                return Err(format!("Invalid sprite slot {slot}"));
                            }
                        }
                    }
                }
                Op::Choice { items } => {
                    for c in items {
                        if let Some(e) = &c.condition {
                            e.validate()?;
                        }
                    }
                }
                _ => {}
            }
            let mut targets = Vec::new();
            match &ins.op {
                Op::Call { target } | Op::Jump { target } | Op::Branch { target, .. } => {
                    targets.push(*target)
                }
                Op::Choice { items } => {
                    if items.is_empty() {
                        return Err(format!("Empty choice {id}"));
                    }
                    targets.extend(items.iter().map(|c| c.target));
                }
                _ => {}
            }
            if targets.iter().any(|t| *t >= self.ops.len()) {
                return Err(format!("Out-of-range target at {}:{}", ins.file, ins.line));
            }
        }
        if self.labels.values().any(|v| *v >= self.ops.len()) {
            return Err("Invalid label table".into());
        }
        Ok(())
    }
}

pub const COMMANDS: &[&str] = &[
    "tsuki_bg",
    "tsuki_cg",
    "tsuki_word_bg",
    "tsuki_solid",
    "tsuki_ld",
    "tsuki_cl",
    "tsuki_monocro",
    "tsuki_clear_stage",
    "tsuki_reset_run_state",
    "tsuki_play_bgm",
    "tsuki_play_se",
    "tsuki_play_ambient",
    "stop_music",
    "stop_ambient",
    "tsuki_stop_wave",
    "tsuki_stop_sfx",
    "native_phase_show",
    "native_phase_hide",
    "tsuki_flash",
    "tsuki_cinematic_pulse",
    "hpunch",
    "vpunch",
];
impl Expr {
    pub fn validate(&self) -> Result<(), String> {
        self.validate_depth(0)
    }
    fn validate_depth(&self, depth: usize) -> Result<(), String> {
        if depth > 64 {
            return Err("Expression depth limit".into());
        }
        match self {
            Self::Literal {
                value: Value::Number(n),
            } if !n.is_finite() => return Err("Non-finite value".into()),
            Self::Unary { op, value } => {
                if !["not", "neg"].contains(&op.as_str()) {
                    return Err("Unknown unary op".into());
                }
                value.validate_depth(depth + 1)?;
            }
            Self::Binary { op, left, right } => {
                if !["add", "sub", "mul", "div", "and", "or"].contains(&op.as_str()) {
                    return Err("Unknown binary op".into());
                }
                left.validate_depth(depth + 1)?;
                right.validate_depth(depth + 1)?;
            }
            Self::Compare { op, left, right } => {
                if !["eq", "ne", "gt", "ge", "lt", "le"].contains(&op.as_str()) {
                    return Err("Unknown comparison".into());
                }
                left.validate_depth(depth + 1)?;
                right.validate_depth(depth + 1)?;
            }
            Self::Query { name, args } => {
                if ![
                    "max",
                    "min",
                    "int",
                    "get_cleared_endings_count",
                    "get_flowchart_node",
                    "tsuki_format_save_name",
                    "can_enter_hisui_unlocked",
                    "can_enter_kohaku",
                    "can_enter_cleared_branch",
                    "can_enter_far_side",
                    "can_enter_ark_good",
                    "is_tsukishoku_unlocked",
                ]
                .contains(&name.as_str())
                {
                    return Err("Unknown query".into());
                }
                for a in args {
                    a.validate_depth(depth + 1)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}
