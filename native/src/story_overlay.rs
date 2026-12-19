//! Optional local prose overlay. No control-flow or save identity changes.
use crate::ir::{Op, Program};
use serde::Deserialize;
use std::{collections::BTreeMap, io::Read, path::Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Overlay {
    version: u32,
    source_id: String,
    replacements: Vec<Replacement>,
    #[serde(default)]
    choices: Vec<ChoiceCaption>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Replacement {
    pc: usize,
    before: String,
    after: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChoiceCaption {
    pc: usize,
    item: usize,
    before: String,
    after: String,
}

#[derive(Default)]
pub struct Applied {
    pub dialogue_count: usize,
    captions: BTreeMap<(usize, usize), String>,
}
impl Applied {
    pub fn caption(&self, pc: usize, item: usize) -> Option<&str> {
        self.captions.get(&(pc, item)).map(String::as_str)
    }
    pub fn caption_count(&self) -> usize {
        self.captions.len()
    }
}

fn tags(text: &str) -> impl Iterator<Item = &str> {
    text.split_inclusive('}')
        .filter_map(|part| part.rsplit_once('{').map(|(_, tag)| tag))
}

pub fn apply_local(program: &mut Program, root: &Path) -> Result<Applied, String> {
    let data = crate::pak::Data::open(root).map_err(|e| e.to_string())?;
    apply_data(program, &data)
}

pub(crate) fn apply_data(
    program: &mut Program,
    source: &crate::pak::Data,
) -> Result<Applied, String> {
    let path = Path::new("hawkwin-text.json");
    let file = match source.reader("hawkwin-text.json") {
        Ok(file) => file,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Applied::default()),
        Err(err) => return Err(format!("{}: {err}", path.display())),
    };
    const LIMIT: usize = 8 * 1024 * 1024;
    let mut data = Vec::new();
    file.take((LIMIT + 1) as u64)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    if data.len() > LIMIT {
        return Err("Hawkwin overlay exceeds 8 MiB".into());
    }
    let overlay: Overlay =
        serde_json::from_slice(&data).map_err(|err| format!("{}: {err}", path.display()))?;
    if !matches!(overlay.version, 1 | 2)
        || (overlay.version == 1 && !overlay.choices.is_empty())
        || overlay.source_id != program.source_id
    {
        return Err("Hawkwin overlay does not match this story; rerun import_hawkwin.py".into());
    }
    let mut previous = None;
    for entry in &overlay.replacements {
        if previous.is_some_and(|pc| pc >= entry.pc) {
            return Err("Duplicate or unordered Hawkwin entries".into());
        }
        previous = Some(entry.pc);
        if !matches!(program.ops.get(entry.pc).map(|row| &row.op), Some(Op::Text {text}) if text == &entry.before)
            || entry.after.is_empty()
            || entry.after.chars().any(char::is_control)
            || !tags(&entry.before).eq(tags(&entry.after))
            || entry.after.matches('{').count() != entry.before.matches('{').count()
            || entry.after.matches('}').count() != entry.before.matches('}').count()
            || crate::text::parse(&entry.after).is_err()
        {
            return Err(format!(
                "Invalid Hawkwin text replacement at PC {}",
                entry.pc
            ));
        }
    }
    let mut captions = BTreeMap::new();
    for entry in overlay.choices {
        let current = match program.ops.get(entry.pc).map(|row| &row.op) {
            Some(Op::Choice { items }) => items.get(entry.item),
            _ => None,
        };
        let valid_jump = current.and_then(|item| program.ops.get(item.target))
            .is_some_and(|row| matches!(&row.op, Op::Jump {target} if matches!(program.ops.get(*target).map(|row| &row.op), Some(Op::Label {..}))));
        if !current.is_some_and(|item| item.caption == entry.before)
            || !valid_jump
            || entry.after.trim().is_empty()
            || entry.after.chars().any(char::is_control)
            || entry.after.contains(['{', '}'])
            || captions
                .insert((entry.pc, entry.item), entry.after)
                .is_some()
        {
            return Err(format!(
                "Invalid Hawkwin choice caption at PC {} item {}",
                entry.pc, entry.item
            ));
        }
    }
    let dialogue_count = overlay.replacements.len();
    for entry in overlay.replacements {
        program.ops[entry.pc].op = Op::Text { text: entry.after };
    }
    Ok(Applied {
        dialogue_count,
        captions,
    })
}
