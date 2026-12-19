//! Source-specific flowchart data, unlock policy and traversal independent of SDL.
use crate::{
    ir::{Program, Value},
    vm::Vm,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub struct Filter {
    pub key: &'static str,
    pub chinese: &'static str,
    pub english: &'static str,
}
pub const FILTERS: [Filter; 10] = [
    Filter {
        key: "all",
        chinese: "全部",
        english: "All",
    },
    Filter {
        key: "near",
        chinese: "表線",
        english: "Near",
    },
    Filter {
        key: "far",
        chinese: "里線",
        english: "Far",
    },
    Filter {
        key: "common",
        chinese: "共通",
        english: "Common",
    },
    Filter {
        key: "arc",
        chinese: "愛爾奎特",
        english: "Arcueid",
    },
    Filter {
        key: "ciel",
        chinese: "希耶爾",
        english: "Ciel",
    },
    Filter {
        key: "akiha",
        chinese: "秋葉",
        english: "Akiha",
    },
    Filter {
        key: "hisui",
        chinese: "翡翠",
        english: "Hisui",
    },
    Filter {
        key: "kohaku",
        chinese: "琥珀",
        english: "Kohaku",
    },
    Filter {
        key: "extra",
        chinese: "月蝕與課堂",
        english: "Extras",
    },
];
// Explicit original overrides for secondary epilogues/dojo labels. Checked against the reference.
pub const LABEL_ALIASES: &[(&str, &str)] = &[
    ("f52a", "arc_09"),
    ("s52", "arc_09"),
    ("f520", "arc_09"),
    ("s520", "arc_09"),
    ("f53a", "arc_10"),
    ("s53", "arc_10"),
    ("f521", "arc_10"),
    ("s521", "arc_10"),
    ("f527", "ciel_06"),
    ("s527", "ciel_06"),
    ("f526", "ciel_07"),
    ("s526", "ciel_07"),
    ("f541", "aki_08"),
    ("s541", "aki_08"),
    ("f542", "aki_09"),
    ("s542", "aki_09"),
    ("f530", "his_06"),
    ("s530", "his_06"),
    ("f531", "his_07"),
    ("s531", "his_07"),
    ("f545", "koh_06"),
    ("s545", "koh_06"),
];
pub const CAST_EN: &[(&str, &str)] = &[
    ("远野志贵", "Shiki Tohno"),
    ("苍崎青子", "Aoko Aozaki"),
    ("乾有彦", "Arihiko Inui"),
    ("希耶尔", "Ciel"),
    ("弓塚五月", "Satsuki Yumizuka"),
    ("翡翠", "Hisui"),
    ("琥珀", "Kohaku"),
    ("远野秋叶", "Akiha Tohno"),
    ("爱尔奎特", "Arcueid"),
    ("尼禄·卡欧斯", "Nrvnqsr Chaos"),
    ("罗阿", "Roa"),
    ("远野四季", "SHIKI Tohno"),
    ("知得留老师", "Ciel-Sensei"),
    ("罗阿博士", "Dr. Roa"),
];
pub const BADGES: &[(&str, &str)] = &[
    ("arc_09", "TRUE"),
    ("arc_10", "GOOD"),
    ("ciel_06", "TRUE"),
    ("ciel_07", "GOOD"),
    ("aki_08", "TRUE"),
    ("aki_09", "NORMAL"),
    ("his_06", "TRUE"),
    ("his_07", "GOOD"),
    ("koh_06", "TRUE"),
    ("ext_07", "ECLIPSE"),
];
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Node {
    pub id: String,
    pub cat: String,
    pub day: String,
    pub title: String,
    pub sub: String,
    pub seen_label: String,
    pub branch_label: String,
    pub mode: String,
    pub thumb: String,
    pub cast: String,
    pub desc: String,
    pub branch_info: String,
    pub preset: BTreeMap<String, Value>,
}
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub kind: String,
}
#[derive(Clone, Debug)]
pub struct Chart {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub english: BTreeMap<String, [String; 4]>,
    index: BTreeMap<String, usize>,
}
pub struct Fields<'a> {
    pub day: &'a str,
    pub title: &'a str,
    pub desc: &'a str,
    pub branch: &'a str,
}
pub fn label_map(metadata: &serde_json::Value) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    if let Some(nodes) = metadata["FLOWCHART_NODES"].as_array() {
        for node in nodes {
            if let Some(id) = node["id"].as_str() {
                for field in ["branch_label", "seen_label"] {
                    if let Some(label) = node[field].as_str().filter(|s| !s.is_empty()) {
                        map.insert(label.into(), id.into());
                    }
                }
            }
        }
        for (label, id) in LABEL_ALIASES {
            if nodes.iter().any(|n| n["id"].as_str() == Some(*id)) {
                map.insert((*label).into(), (*id).into());
            }
        }
    }
    map
}
impl Chart {
    pub fn from_metadata(metadata: &serde_json::Value) -> Result<Self, String> {
        let nodes: Vec<Node> = serde_json::from_value(metadata["FLOWCHART_NODES"].clone())
            .map_err(|e| format!("Invalid chart nodes: {e}"))?;
        if nodes.is_empty() {
            return Err("Empty chart".into());
        }
        let mut index = BTreeMap::new();
        for (i, n) in nodes.iter().enumerate() {
            if n.id.is_empty() || index.insert(n.id.clone(), i).is_some() {
                return Err(format!("Duplicate/empty chart node {}", n.id));
            }
            if !["continue", "scene"].contains(&n.mode.as_str()) {
                return Err(format!("Invalid chart mode {}", n.mode));
            }
            if !FILTERS.iter().any(|f| f.key == n.cat) {
                return Err(format!("Invalid chart category {}", n.cat));
            }
            if n.thumb.contains("..") || n.thumb.contains('\\') || !n.thumb.starts_with("images/") {
                return Err(format!("Invalid chart thumbnail {}", n.thumb));
            }
        }
        let raw: Vec<[String; 3]> = serde_json::from_value(metadata["FC_MASTER_EDGES"].clone())
            .map_err(|e| format!("Invalid chart edges: {e}"))?;
        let mut edges = Vec::new();
        for [from, to, kind] in raw {
            if !index.contains_key(&from) || !index.contains_key(&to) {
                return Err(format!("Unresolved chart edge {from}->{to}"));
            }
            if ![
                "split",
                "merge",
                "horiz",
                "fork_side",
                "eclipse_side",
                "eclipse",
            ]
            .contains(&kind.as_str())
            {
                return Err(format!("Invalid edge kind {kind}"));
            }
            edges.push(Edge { from, to, kind });
        }
        let english = serde_json::from_value(metadata["FC_EN_DETAILS"].clone())
            .map_err(|e| format!("Invalid chart English details: {e}"))?;
        Ok(Self {
            nodes,
            edges,
            english,
            index,
        })
    }
    pub fn index(&self, id: &str) -> Option<usize> {
        self.index.get(id).copied()
    }
    pub fn indices(&self, filter: usize) -> Vec<usize> {
        let key = FILTERS[filter.min(FILTERS.len() - 1)].key;
        self.nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| match key {
                "all" => true,
                "near" => ["common", "arc", "ciel"].contains(&n.cat.as_str()),
                "far" => n.id == "com_05" || ["akiha", "hisui", "kohaku"].contains(&n.cat.as_str()),
                _ => n.cat == key,
            })
            .map(|(i, _)| i)
            .collect()
    }
    pub fn incoming(&self, index: usize) -> Vec<usize> {
        self.edges
            .iter()
            .filter(|e| e.to == self.nodes[index].id)
            .map(|e| self.index[&e.from])
            .collect()
    }
    pub fn outgoing(&self, index: usize) -> Vec<usize> {
        self.edges
            .iter()
            .filter(|e| e.from == self.nodes[index].id)
            .map(|e| self.index[&e.to])
            .collect()
    }
    pub fn fields(&self, index: usize, english: bool) -> Fields<'_> {
        let n = &self.nodes[index];
        if let Some(e) = self.english.get(&n.id).filter(|_| english) {
            return Fields {
                day: &e[0],
                title: &e[1],
                desc: &e[2],
                branch: &e[3],
            };
        }
        Fields {
            day: &n.day,
            title: &n.title,
            desc: &n.desc,
            branch: &n.branch_info,
        }
    }
    pub fn cast(&self, index: usize, english: bool) -> String {
        let cast = &self.nodes[index].cast;
        if !english {
            return cast.clone();
        }
        cast.split('、')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| {
                CAST_EN
                    .iter()
                    .find(|(zh, _)| *zh == s)
                    .map(|(_, en)| *en)
                    .unwrap_or(s)
            })
            .collect::<Vec<_>>()
            .join(", ")
    }
    pub fn available(&self, index: usize, p: &Program) -> bool {
        let n = &self.nodes[index];
        p.labels.contains_key(&n.branch_label) && p.labels.contains_key(&n.seen_label)
    }
    pub fn unlocked(&self, index: usize, p: &Program, vm: &Vm) -> bool {
        if !self.available(index, p) {
            return false;
        }
        if vm.get("persistent.unlock_all_routes").truth() {
            return true;
        }
        let n = &self.nodes[index];
        if n.id == "com_00" {
            return true;
        }
        if n.id == "ext_07" {
            return vm.gate("is_tsukishoku_unlocked");
        }
        vm.global.seen_labels.contains(&n.seen_label)
            || vm.global.seen_labels.contains(&n.branch_label)
    }
    pub fn current(&self, vm: &Vm) -> Option<usize> {
        self.index(&vm.get("current_fc_node_id").text())
    }
    pub fn badge(&self, index: usize) -> &str {
        BADGES
            .iter()
            .find(|(id, _)| *id == self.nodes[index].id)
            .map(|(_, b)| *b)
            .unwrap_or("")
    }
}
