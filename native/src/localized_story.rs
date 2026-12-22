//! Read-only, complete text replacement on top of an unchanged BlueGlass IR.
//! An incomplete source audit must never be accepted as a runtime catalogue.
use crate::ir::{Op, Program};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub const MAX_BYTES: u64 = 32 * 1024 * 1024;
const MAX_LINE_BYTES: usize = 8192;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub enum Language {
    #[default]
    #[serde(rename = "zh")]
    Chinese,
    #[serde(rename = "en")]
    English,
    #[serde(rename = "ja")]
    Japanese,
}

impl Language {
    pub fn code(self) -> &'static str {
        match self {
            Self::Chinese => "zh",
            Self::English => "en",
            Self::Japanese => "ja",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Chinese => "中文",
            Self::English => "English",
            Self::Japanese => "日本語",
        }
    }
    pub fn asset(self) -> Option<&'static str> {
        match self {
            Self::Chinese => None,
            Self::English => Some("locale/en.json"),
            Self::Japanese => Some("locale/ja.json"),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Payload {
    version: u32,
    source_id: String,
    language: Language,
    dialogue: Vec<Line>,
    choices: Vec<OptionText>,
    ui: BTreeMap<String, String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Line {
    pc: usize,
    text: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OptionText {
    pc: usize,
    item: usize,
    target: usize,
    text: String,
}

pub struct Catalogue {
    payload: Payload,
    // Digest of the exact local package, not part of Program.source_id. A save
    // contains language-specific prose and cursors; a different revision is a
    // different save namespace and cannot accidentally read those snapshots.
    edition: String,
}

fn caption_valid(value: &str) -> bool {
    !value.trim().is_empty()
        && value.len() <= MAX_LINE_BYTES
        && !value.contains(['{', '}'])
        && !value.chars().any(char::is_control)
}

fn tag_sequence(mut text: &str) -> Option<Vec<&str>> {
    let mut tags = Vec::new();
    while let Some((before, after)) = text.split_once('{') {
        let (tag, rest) = after.split_once('}')?;
        if before.contains('}') || tag.contains('{') {
            return None;
        }
        tags.push(tag);
        text = rest;
    }
    (!text.contains('}')).then_some(tags)
}

fn dialogue_valid(old: &str, value: &str) -> bool {
    if value.len() > MAX_LINE_BYTES || value.chars().any(|c| c.is_control() && c != '\n') {
        return false;
    }
    let Some(tags) = tag_sequence(value) else {
        return false;
    };
    if tag_sequence(old).as_ref() != Some(&tags) {
        return false;
    }
    match (crate::text::plain(old), crate::text::plain(value)) {
        (Ok(before), Ok(after)) => before.trim().is_empty() == after.trim().is_empty(),
        _ => false,
    }
}

impl Catalogue {
    pub fn decode(program: &Program, expected: Language, bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() as u64 > MAX_BYTES {
            return Err("Language catalogue exceeds size limit".into());
        }
        let payload: Payload = serde_json::from_slice(bytes).map_err(|error| {
            format!(
                "Invalid language catalogue JSON at {}:{}",
                error.line(),
                error.column()
            )
        })?;
        if payload.version != 1 || payload.language != expected || expected == Language::Chinese {
            return Err("Language catalogue version or language mismatch".into());
        }
        if payload.ui.len() > 2048
            || payload.ui.iter().any(|(key, value)| {
                key.is_empty()
                    || key.len() > 2048
                    || !caption_valid(value)
                    || key.matches("%slot%").count() != value.matches("%slot%").count()
            })
        {
            return Err("Invalid language UI catalogue".into());
        }
        let catalogue = Self {
            payload,
            edition: format!("{:x}", Sha256::digest(bytes)),
        };
        catalogue.validate_against(program)?;
        Ok(catalogue)
    }
    pub fn load(
        program: &Program,
        data: &crate::pak::Data,
        language: Language,
    ) -> Result<Self, String> {
        let path = language.asset().ok_or("Chinese uses the base story")?;
        let bytes = data
            .read(path, MAX_BYTES)
            .map_err(|error| format!("{path}: {error}"))?;
        Self::decode(program, language, &bytes)
    }
    pub fn language(&self) -> Language {
        self.payload.language
    }
    pub fn edition(&self) -> &str {
        &self.edition
    }
    pub fn ui(&self, key: &str) -> Option<&str> {
        self.payload.ui.get(key).map(String::as_str)
    }

    fn validate_against(&self, program: &Program) -> Result<(), String> {
        if self.payload.source_id != program.source_id {
            return Err("Language catalogue belongs to another story version".into());
        }
        let mut dialogue = self.payload.dialogue.iter();
        let mut choices = self.payload.choices.iter();
        for (pc, instruction) in program.ops.iter().enumerate() {
            match &instruction.op {
                Op::Text { text } => {
                    if !dialogue
                        .next()
                        .is_some_and(|line| line.pc == pc && dialogue_valid(text, &line.text))
                    {
                        return Err(format!("Missing or invalid translated dialogue at PC {pc}"));
                    }
                }
                Op::Choice { items } => {
                    for (item, original) in items.iter().enumerate() {
                        if !choices.next().is_some_and(|line| {
                            line.pc == pc
                                && line.item == item
                                && line.target == original.target
                                && caption_valid(&line.text)
                        }) {
                            return Err(format!(
                                "Missing or invalid translated choice at PC {pc}, item {item}"
                            ));
                        }
                    }
                }
                _ => (),
            }
        }
        if dialogue.next().is_some() || choices.next().is_some() {
            return Err("Extra or duplicate language rows".into());
        }
        Ok(())
    }
    /// Validate the whole replacement before touching a single instruction.
    /// Repeating with the same catalogue restores the original strings in place.
    pub fn swap(&mut self, program: &mut Program) -> Result<(), String> {
        self.validate_against(program)?;
        self.swap_checked(program);
        Ok(())
    }
    #[cfg(feature = "frontend")]
    pub(crate) fn replace(
        program: &mut Program,
        active: &mut Option<Self>,
        mut next: Option<Self>,
    ) -> Result<(), String> {
        if let Some(old) = active.as_ref() {
            old.validate_against(program)?;
        }
        if let Some(catalogue) = next.as_ref() {
            catalogue.validate_against(program)?;
        }
        if let Some(old) = active.as_mut() {
            old.swap_checked(program);
        }
        if let Some(catalogue) = next.as_mut() {
            catalogue.swap_checked(program);
        }
        *active = next;
        Ok(())
    }

    fn swap_checked(&mut self, program: &mut Program) {
        for line in &mut self.payload.dialogue {
            let Op::Text { text } = &mut program.ops[line.pc].op else {
                unreachable!()
            };
            std::mem::swap(text, &mut line.text);
        }
        for line in &mut self.payload.choices {
            let Op::Choice { items } = &mut program.ops[line.pc].op else {
                unreachable!()
            };
            std::mem::swap(&mut items[line.item].caption, &mut line.text);
        }
    }
}
