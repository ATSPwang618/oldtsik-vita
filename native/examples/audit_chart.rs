//! Export full native flowchart data and label tracker for independent reference auditing.
use blueglass_native::{
    chart::{self, Chart},
    ir::Program,
};
use serde_json::json;
use std::path::Path;
fn main() -> Result<(), String> {
    let p = Program::load(Path::new("local-data/story.json"))?;
    let c = Chart::from_metadata(&p.metadata)?;
    let missing = c
        .nodes
        .iter()
        .enumerate()
        .filter(|(i, _)| !c.available(*i, &p))
        .map(|(_, n)| n.id.clone())
        .collect::<Vec<_>>();
    let report = json!({"source_id":p.source_id,"nodes":c.nodes,"edges":c.edges,"english":c.english,
 "label_map":chart::label_map(&p.metadata),"cast_translations":chart::CAST_EN.iter().copied().collect::<std::collections::BTreeMap<_,_>>(),
 "ending_badges":chart::BADGES.iter().copied().collect::<std::collections::BTreeMap<_,_>>(),"unavailable_nodes":missing});
    println!(
        "{}",
        serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?
    );
    Ok(())
}
