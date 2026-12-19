//! Source-specific heroine/ending presentation policy. No renderer or platform calls.
use crate::{ir::Value, vm::Vm};
use serde::Serialize;
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Ending {
    pub flag: &'static str,
    pub label: &'static str,
    pub chinese: &'static str,
    pub english: &'static str,
    pub node: &'static str,
    pub heroine: usize,
}
pub const ENDINGS: [Ending; 9] = [
    Ending {
        flag: "clear_ark_true",
        label: "s52a",
        chinese: "TRUE · 月姬",
        english: "TRUE · Moon Princess",
        node: "arc_09",
        heroine: 0,
    },
    Ending {
        flag: "clear_ark_good",
        label: "s53a",
        chinese: "GOOD · 黎明之月",
        english: "GOOD · Dawn Moon",
        node: "arc_10",
        heroine: 0,
    },
    Ending {
        flag: "clear_ciel_true",
        label: "s310",
        chinese: "TRUE · 日光",
        english: "TRUE · Sunlight",
        node: "ciel_06",
        heroine: 1,
    },
    Ending {
        flag: "clear_ciel_good",
        label: "s308",
        chinese: "GOOD · 白昼之梦",
        english: "GOOD · Daydream",
        node: "ciel_07",
        heroine: 1,
    },
    Ending {
        flag: "clear_akiha_true",
        label: "s385",
        chinese: "TRUE · 苍之月",
        english: "TRUE · Blue Moon",
        node: "aki_08",
        heroine: 2,
    },
    Ending {
        flag: "clear_akiha_good",
        label: "s384",
        chinese: "NORMAL · 远方的苇莺",
        english: "NORMAL · Distant Warbler",
        node: "aki_09",
        heroine: 2,
    },
    Ending {
        flag: "clear_hisui_true",
        label: "s412",
        chinese: "TRUE · 真昼之月",
        english: "TRUE · Midday Moon",
        node: "his_06",
        heroine: 3,
    },
    Ending {
        flag: "clear_hisui_good",
        label: "s413",
        chinese: "GOOD · 日向之梦",
        english: "GOOD · Sunny Dream",
        node: "his_07",
        heroine: 3,
    },
    Ending {
        flag: "clear_kohaku_true",
        label: "s429",
        chinese: "TRUE · 向阳之庭",
        english: "TRUE · Sunny Garden",
        node: "koh_06",
        heroine: 4,
    },
];
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Heroine {
    pub key: &'static str,
    pub chinese: &'static str,
    pub english: &'static str,
    pub variable: &'static str,
    pub color: &'static str,
    pub maximum: u32,
    pub warm_threshold: u32,
    pub endings: &'static [usize],
}
pub const HEROINES: [Heroine; 5] = [
    Heroine {
        key: "arc",
        chinese: "爱尔奎特",
        english: "Arcueid",
        variable: "ark_regard",
        color: "#f2dca4",
        maximum: 19,
        warm_threshold: 8,
        endings: &[0, 1],
    },
    Heroine {
        key: "ciel",
        chinese: "希耶尔",
        english: "Ciel",
        variable: "ciel_regard",
        color: "#d5e6f9",
        maximum: 14,
        warm_threshold: 6,
        endings: &[2, 3],
    },
    Heroine {
        key: "akiha",
        chinese: "远野秋叶",
        english: "Akiha",
        variable: "akiha_regard",
        color: "#edafb9",
        maximum: 12,
        warm_threshold: 5,
        endings: &[4, 5],
    },
    Heroine {
        key: "hisui",
        chinese: "翡翠",
        english: "Hisui",
        variable: "hisui_regard",
        color: "#abe1d4",
        maximum: 7,
        warm_threshold: 4,
        endings: &[6, 7],
    },
    Heroine {
        key: "kohaku",
        chinese: "琥珀",
        english: "Kohaku",
        variable: "kohaku_regard",
        color: "#edb6b9",
        maximum: 5,
        warm_threshold: 3,
        endings: &[8],
    },
];
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct ProfileState {
    pub value: u32,
    pub live: bool,
    pub warm: bool,
    pub fraction: f64,
    pub endings: Vec<bool>,
}
pub fn value(v: &Value) -> u32 {
    let number = match v {
        Value::Number(n) => *n,
        Value::Bool(b) => u32::from(*b) as f64,
        Value::Text(s) => s.trim().parse::<i64>().unwrap_or(0) as f64,
        _ => 0.0,
    };
    if number.is_finite() {
        number.trunc().max(0.0) as u32
    } else {
        0
    }
}
pub fn cleared(vm: &Vm, index: usize) -> bool {
    let e = &ENDINGS[index];
    vm.number(&format!("persistent.{}", e.flag)) > 0.0 || vm.global.seen_labels.contains(e.label)
}
pub fn visible(vm: &Vm, index: usize) -> bool {
    vm.get("persistent.unlock_all_routes").truth() || cleared(vm, index)
}
pub fn profile(vm: &Vm, index: usize, live: bool) -> ProfileState {
    let h = &HEROINES[index];
    let v = if live { value(&vm.get(h.variable)) } else { 0 };
    let endings = h
        .endings
        .iter()
        .map(|e| visible(vm, *e))
        .collect::<Vec<_>>();
    ProfileState {
        value: v,
        live,
        warm: v >= h.warm_threshold || endings.iter().any(|b| *b),
        fraction: (v as f64 / h.maximum as f64).min(1.0),
        endings,
    }
}
