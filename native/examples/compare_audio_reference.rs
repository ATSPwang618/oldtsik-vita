//! Original helper calls vs the production native resolver and VM audio requests.
//! Loadability is synthetic; no decoding, playback timing, or hardware parity is claimed.
use blueglass_native::{
    audio,
    ir::{Expr, Instruction, Op, Program, Value},
    vm::Vm,
};
use serde_json::{json, Value as Json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, path::Path};
fn read(path: &Path) -> Result<Json, String> {
    serde_json::from_slice(&std::fs::read(path).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())
}
fn main() -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let cases = read(&root.join("validation/audio-resolution-cases.json"))?;
    let mut args = std::env::args_os().skip(1);
    let reference_path = args
        .next()
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| root.join("validation/audio-resolution-reference.json"));
    let report_path = args
        .next()
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| root.join("validation/audio-resolution-comparison.json"));
    if args.next().is_some() {
        return Err("Usage: compare_audio_reference [REFERENCE_JSON [REPORT_JSON]]".into());
    }
    let reference = read(&reference_path)?;
    let case_bytes = std::fs::read(root.join("validation/audio-resolution-cases.json"))
        .map_err(|e| e.to_string())?;
    if reference["cases_sha256"].as_str()
        != Some(format!("{:x}", Sha256::digest(&case_bytes)).as_str())
    {
        return Err("Reference case input hash differs".into());
    }
    if cases.as_array().is_none_or(|v| v.is_empty()) {
        return Err("No audio cases".into());
    }
    if reference["save_persistent"] != false {
        return Err("Reference writes persistent".into());
    }
    let expected_source = reference["source_sha256"]["core/engine_state.rpy"]
        .as_str()
        .ok_or("Missing source hash")?;
    let source = root
        .parent()
        .ok_or("No workspace")?
        .join("old-game/BlueGlassHD-2.2.1-win/game/core/engine_state.rpy");
    if format!(
        "{:x}",
        Sha256::digest(std::fs::read(source).map_err(|e| e.to_string())?)
    ) != expected_source
    {
        return Err("Reference helper source changed".into());
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let fixture = std::env::temp_dir().join(format!(
        "blueglass-audio-resolution-{}-{stamp}",
        std::process::id()
    ));
    std::fs::create_dir(&fixture).map_err(|e| e.to_string())?;
    let mut actual = Vec::new();
    for (index, case) in cases
        .as_array()
        .ok_or("Invalid case array")?
        .iter()
        .enumerate()
    {
        let data = fixture.join(index.to_string());
        std::fs::create_dir_all(data.join("audio")).map_err(|e| e.to_string())?;
        let asset = case["asset"].as_str().ok_or("Missing asset")?;
        if asset.is_empty()
            || !asset
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
        {
            return Err("Noncanonical audio case asset".into());
        }
        for available in case["available"]
            .as_array()
            .ok_or("Invalid availability set")?
        {
            let relative = available.as_str().ok_or("Invalid fixture path")?;
            if !audio::EXTENSIONS
                .iter()
                .any(|ext| relative == format!("audio/{asset}.{ext}"))
            {
                return Err("Unsafe fixture path".into());
            }
            std::fs::write(data.join(relative), b"resolver fixture, not encoded sound")
                .map_err(|e| e.to_string())?;
        }
        let kind = case["kind"].as_str().ok_or("Missing kind")?;
        let name = match kind {
            "music" => "tsuki_play_bgm",
            "ambient" => "tsuki_play_ambient",
            "effect" => "tsuki_play_se",
            _ => return Err("Unknown audio kind".into()),
        };
        let program = Program {
            version: 1,
            source_id: "audio-oracle-fixture".into(),
            labels: BTreeMap::from([("start".into(), 0)]),
            defaults: BTreeMap::new(),
            metadata: Json::Null,
            ops: vec![
                Instruction {
                    file: "audio-cases".into(),
                    line: index + 1,
                    op: Op::Command {
                        name: name.into(),
                        args: vec![Expr::Literal {
                            value: Value::Text(asset.into()),
                        }],
                        kwargs: BTreeMap::new(),
                    },
                },
                Instruction {
                    file: "audio-cases".into(),
                    line: index + 1,
                    op: Op::End,
                },
            ],
        };
        let mut vm = Vm::new(&program, "start")?;
        vm.run(&program)?;
        let resolved = audio::resolve(&data, asset).map(|path| {
            path.strip_prefix(&data)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/")
        });
        // Projection of resolver output and native VM fades onto the original call contract.
        // SDL mixer channel allocation/if_changed behavior has separate integration tests.
        let calls = match resolved.as_ref() {
            None => vec![],
            Some(path) => match kind {
                "music" => vec![
                    json!({"path":path,"channel":"music","loop":true,"fadein":vm.state.audio.music_fade_ms as f64/1000.0,"if_changed":true}),
                ],
                "ambient" => vec![
                    json!({"path":path,"channel":"ambient","loop":true,"fadein":vm.state.audio.ambient_fade_ms as f64/1000.0,"if_changed":true}),
                ],
                _ => vec![json!({"path":path,"channel":"sound","loop":false,"if_changed":false})],
            },
        };
        actual.push(json!({"id":case["id"],"resolved":resolved,"calls":calls}));
    }
    let expected = reference["cases"]
        .as_array()
        .ok_or("Invalid reference results")?;
    let mut differences = Vec::new();
    if actual.len() != expected.len() {
        differences.push("Case count".to_owned());
    }
    for (a, b) in actual.iter().zip(expected) {
        if a != b {
            differences.push(format!("{}: native={a} reference={b}", a["id"]));
        }
    }
    let report = json!({"cases":actual.len(),"differences":differences,"reference_runtime":reference["runtime"],
        "reference_source_sha256":reference["source_sha256"],"save_isolation":{"basedir":reference["basedir"],"gamedir":reference["gamedir"],"savedir":reference["savedir"],"extra_savedirs":reference["extra_savedirs"],"save_persistent":reference["save_persistent"]},
        "native_fixture_directory":fixture,"scope":"Original helpers executed with controlled loadable/play/is_playing. Native production resolver and VM default-fade requests projected to original call shape. Canonical IDs from current story only. Not actual audio output, decoder/fade timing, noncanonical argument normalization, busy SFX pool, full route or Vita validation."});
    std::fs::write(
        report_path,
        serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    println!(
        "{} original-helper resolution cases, {} differences; no sound output tested",
        actual.len(),
        differences.len()
    );
    if !differences.is_empty() {
        return Err(differences.join("\n"));
    }
    Ok(())
}
