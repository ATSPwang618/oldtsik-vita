use blueglass_native::{localized_story::Language, localized_ui};

#[test]
fn japanese_dynamic_names_footer_and_confirmation_templates_have_real_translations() {
    assert_eq!(
        localized_ui::lookup(Language::Japanese, "愛爾奎特"),
        Some("アルクェイド")
    );
    assert_eq!(
        localized_ui::lookup(Language::Japanese, "上一頁"),
        Some("前へ")
    );
    assert_eq!(
        localized_ui::lookup(Language::Japanese, "選項設置"),
        Some("オプション")
    );
    assert_eq!(
        localized_ui::lookup(Language::Japanese, "讀取存檔 %slot%？"),
        Some("セーブ %slot% を読み込みますか？")
    );
    assert_eq!(
        localized_ui::lookup(Language::English, "愛爾奎特"),
        Some("Arcueid")
    );
    assert_eq!(localized_ui::lookup(Language::Chinese, "愛爾奎特"), None);
    assert_eq!(
        localized_ui::lookup(Language::Japanese, "unknown-scene-description"),
        None
    );
}

#[test]
fn gallery_scene_names_are_built_from_localized_components() {
    let scene = blueglass_native::gallery::Scene {
        base: "ark_01".into(),
        variants: vec![],
    };
    let japanese = scene.label_with(|zh, _| {
        localized_ui::lookup(Language::Japanese, zh)
            .unwrap_or(zh)
            .to_owned()
    });
    assert_eq!(japanese, "アルクェイド · 物語の画像");
    assert_eq!(scene.label(true), "Arcueid · Event");
    assert_eq!(scene.label(false), "愛爾奎特 · 劇情插畫");
}

#[test]
fn save_title_uses_the_same_language_for_label_entry_and_script_query() {
    use blueglass_native::{
        ir::{Expr, Program, Value},
        vm::Vm,
    };
    let program: Program = serde_json::from_value(serde_json::json!({
        "version":1, "source_id":"fixture", "defaults":{}, "labels":{"s20":0},
        "ops":[{"file":"test", "line":1,"op":{"kind":"label","name":"s20"}},
               {"file":"test", "line":2,"op":{"kind":"end"}}],
        "metadata":{"FLOWCHART_NODES":[{"id":"com_00","seen_label":"s20",
            "day":"序章 · 割草之夏","title":"伤痕、直死与魔术之镜","sub":"PROLOGUE"}]}
    }))
    .unwrap();
    let query = Expr::Query {
        name: "tsuki_format_save_name".into(),
        args: vec![Expr::Literal {
            value: Value::Text("com_00".into()),
        }],
    };
    for (lang, expected) in [
        ("zh", "序章 · 割草之夏 · 伤痕、直死与魔术之镜"),
        ("en", "PROLOGUE"),
        ("ja", "序章 · 草刈りの夏 · 傷跡、直死、魔眼殺し"),
    ] {
        let mut vm = Vm::new(&program, "s20").unwrap();
        vm.global
            .vars
            .insert("persistent.ui_lang".into(), Value::Text(lang.into()));
        vm.run(&program).unwrap();
        assert_eq!(vm.get("save_name").text(), expected);
        assert_eq!(vm.eval(&query).unwrap().text(), expected);
    }
}
