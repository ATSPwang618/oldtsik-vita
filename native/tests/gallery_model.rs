use blueglass_native::gallery::{scene_base, Catalog, Stats};
use serde_json::json;
use std::collections::BTreeSet;

fn catalog() -> Catalog {
    Catalog::from_metadata(&json!({"GALLERY_DATA": {
        "arc": ["ark_e01", "ark_e02a", "ark_e02b", "ark_e03a1", "ark_e03b2"],
        "ciel": ["cel_e01", "cel_e01b"],
        "akiha": [], "hisui": [], "kohaku": [],
        "others": ["cmo_04a", "cmo_04b", "stk_e01a", "stk_e01b"]
    }}))
    .unwrap()
}
#[test]
fn reference_suffix_grouping_preserves_asset_and_scene_order() {
    for (name, expected) in [
        ("ark_e05a", "ark_e05"),
        ("ark_e05b2", "ark_e05"),
        ("ark_e05", "ark_e05"),
        ("cmo_04b", "cmo_04"),
        ("foo_1ab", "foo_1ab"),
        ("foo_a2", "foo_a2"),
        ("", ""),
        ("月", "月"),
    ] {
        assert_eq!(scene_base(name), expected);
    }
    let c = catalog();
    assert_eq!(
        c.categories.iter().map(|c| c.key).collect::<Vec<_>>(),
        ["all", "arc", "ciel", "akiha", "hisui", "kohaku", "others"]
    );
    let groups = &c.category(1).scenes;
    assert_eq!(
        groups.iter().map(|g| g.base.as_str()).collect::<Vec<_>>(),
        ["ark_e01", "ark_e02", "ark_e03"]
    );
    assert_eq!(groups[1].variants, ["ark_e02a", "ark_e02b"]);
    assert_eq!(groups[2].variants, ["ark_e03a1", "ark_e03b2"]);
    assert_eq!(c.category(0).scenes.len(), 6);
}
#[test]
fn statistics_count_individual_variants_and_distinguish_locked_scenes() {
    let c = catalog();
    let seen = BTreeSet::from(["ark_e02b", "cel_e01b", "cmo_04b"]);
    let unlocked = |name: &str| seen.contains(name);
    assert_eq!(
        c.category(1).stats(unlocked),
        Stats {
            unlocked: 1,
            total: 5,
            unlocked_scenes: 1,
            scenes: 3
        }
    );
    assert_eq!(
        c.category(0).stats(unlocked),
        Stats {
            unlocked: 3,
            total: 11,
            unlocked_scenes: 3,
            scenes: 6
        }
    );
    assert_eq!(c.category(1).stats(unlocked).percent(), 20);
    assert_eq!(c.category(3).stats(unlocked).percent(), 0);
    assert_eq!(c.category(0).stats(|_| true).unlocked, 11);
    assert!(c.open(1, 0, unlocked).is_none());
    let v = c.open(1, 1, unlocked).unwrap();
    assert_eq!(c.current(&v), Some("ark_e02b"));
    assert_eq!(c.viewer_stats(&v, unlocked), (1, 1, 1, 1));
}
#[test]
fn viewer_steps_wrap_reverse_and_skip_locked_variants_within_category() {
    let c = catalog();
    let unlocked = |name: &str| !["ark_e01", "ark_e02a"].contains(&name);
    let mut v = c.open(1, 1, unlocked).unwrap();
    c.step(&mut v, 1, false, unlocked);
    assert_eq!(c.current(&v), Some("ark_e03a1"));
    c.step(&mut v, -1, false, unlocked);
    assert_eq!(c.current(&v), Some("ark_e02b"));
    c.step(&mut v, -1, false, unlocked);
    assert_eq!(c.current(&v), Some("ark_e03b2"));
    assert_eq!(c.viewer_stats(&v, unlocked), (2, 2, 2, 2));
    c.step(&mut v, 1, true, unlocked);
    assert_eq!(c.current(&v), Some("ark_e02b"));
    c.step(&mut v, 1, true, unlocked);
    assert_eq!(c.current(&v), Some("ark_e03a1"));
    let before = v;
    c.step(&mut v, 1, true, |_| false);
    assert_eq!(
        v, before,
        "all-locked/empty navigation must not panic or modulo zero"
    );
    assert!(c.open(3, 0, |_| true).is_none());
    assert!(c.open(20, 0, |_| true).is_none());
}
#[test]
fn malformed_gallery_data_is_reported_not_silently_dropped() {
    assert!(Catalog::from_metadata(&json!({})).is_err());
    assert!(Catalog::from_metadata(&json!({"GALLERY_DATA": {"arc": [42]}})).is_err());
}

#[test]
fn direct_variant_selection_indexes_only_unlocked_images() {
    let c = catalog();
    let unlocked = |name: &str| name != "ark_e02a";
    let mut viewer = c.open(1, 1, unlocked).unwrap();
    assert!(c.select_variant(&mut viewer, 0, unlocked));
    assert_eq!(c.current(&viewer), Some("ark_e02b"));
    let before = viewer;
    assert!(!c.select_variant(&mut viewer, 1, unlocked));
    assert_eq!(viewer, before);
    assert!(c.select_variant(&mut viewer, 0, |_| true));
    assert_eq!(c.current(&viewer), Some("ark_e02a"));
}
