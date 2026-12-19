//! Export native gallery grouping for an independent, read-only reference comparison.
use blueglass_native::{gallery::Catalog, ir::Program};
use serde_json::json;
use std::path::Path;
fn main() -> Result<(), String> {
    let program = Program::load(Path::new("local-data/story.json"))?;
    let gallery = Catalog::from_metadata(&program.metadata)?;
    let categories = gallery.categories.iter().map(|cat| json!({
        "key": cat.key,
        "scenes": cat.scenes.iter().map(|s| json!({"base":s.base,"variants":s.variants})).collect::<Vec<_>>()
    })).collect::<Vec<_>>();
    let output = json!({"source_id":program.source_id, "categories":categories});
    println!(
        "{}",
        serde_json::to_string_pretty(&output).map_err(|e| e.to_string())?
    );
    Ok(())
}
