//! Small project-owned UI dictionaries. Game prose is never embedded here.
use crate::localized_story::Language;
use std::{collections::BTreeMap, sync::OnceLock};

pub fn lookup(language: Language, key: &str) -> Option<&'static str> {
    static ENGLISH: OnceLock<BTreeMap<String, String>> = OnceLock::new();
    static JAPANESE: OnceLock<BTreeMap<String, String>> = OnceLock::new();
    let (cache, source) = match language {
        Language::Chinese => return None,
        Language::English => (
            &ENGLISH,
            include_str!("../../vita_asset_pipeline/ui/en.json"),
        ),
        Language::Japanese => (
            &JAPANESE,
            include_str!("../../vita_asset_pipeline/ui/ja.json"),
        ),
    };
    cache
        .get_or_init(|| serde_json::from_str(source).expect("validated bundled UI dictionary"))
        .get(key)
        .map(String::as_str)
}

// Engine-only notices: existing story packs must not need extra required UI keys.
#[cfg(feature = "frontend")]
pub(crate) fn font_notice(language: Language) -> &'static str {
    match language {
        Language::Chinese => "切換字體中…",
        Language::English => "Switching fonts…",
        Language::Japanese => "フォント切替中…",
    }
}

#[cfg(feature = "frontend")]
pub(crate) fn power_notice(language: Language) -> &'static str {
    match language {
        Language::Chinese => "請勿關機",
        Language::English => "Please do not turn off the system",
        Language::Japanese => "電源を切らないでください",
    }
}
