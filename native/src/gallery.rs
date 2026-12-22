//! Source-specific CG grouping and navigation. No renderer or platform dependencies.
use serde_json::Value;

const CATEGORIES: [(&str, &str, &str); 7] = [
    ("all", "全部典藏", "All"),
    ("arc", "愛爾奎特", "Arcueid"),
    ("ciel", "希耶爾", "Ciel"),
    ("akiha", "遠野秋葉", "Akiha"),
    ("hisui", "翡翠", "Hisui"),
    ("kohaku", "琥珀", "Kohaku"),
    ("others", "回憶", "Memories"),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scene {
    pub base: String,
    pub variants: Vec<String>,
}
impl Scene {
    pub fn label(&self, english: bool) -> String {
        self.label_with(|zh, en| if english { en } else { zh }.to_owned())
    }
    pub fn label_with(&self, translate: impl Fn(&str, &str) -> String) -> String {
        let names = [
            ("ark_", "愛爾奎特", "Arcueid"),
            ("cel_", "希耶爾", "Ciel"),
            ("aki_", "遠野秋葉", "Akiha"),
            ("his_", "翡翠", "Hisui"),
            ("koha_", "琥珀", "Kohaku"),
        ];
        for (prefix, zh, en) in names {
            if let Some(rest) = self.base.strip_prefix(prefix) {
                let (kind_zh, kind_en) = match rest.as_bytes().first() {
                    Some(b'f') => ("終章插畫", "Epilogue"),
                    Some(b'h') => ("親密事件", "Intimate"),
                    _ => ("劇情插畫", "Event"),
                };
                return format!("{} · {}", translate(zh, en), translate(kind_zh, kind_en));
            }
        }
        for (prefix, zh, en) in [
            ("ao_", "蒼崎青子 · 約定", "Aoko · Promise"),
            ("nero_", "尼祿 · 混沌", "Nrvnqsr · Chaos"),
            ("stk_", "弓塚五月 · 夜", "Satsuki · Night"),
            ("hal_", "志貴 · 幻視", "Shiki · Vision"),
            ("cmo_", "記憶斷片", "Memory fragment"),
        ] {
            if self.base.starts_with(prefix) {
                return translate(zh, en);
            }
        }
        self.base.clone()
    }
}

#[derive(Clone, Debug)]
pub struct Category {
    pub key: &'static str,
    pub chinese: &'static str,
    pub english: &'static str,
    pub scenes: Vec<Scene>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub unlocked: usize,
    pub total: usize,
    pub unlocked_scenes: usize,
    pub scenes: usize,
}
impl Stats {
    pub fn percent(&self) -> usize {
        if self.total == 0 {
            0
        } else {
            (self.unlocked as f64 * 100.0 / self.total as f64).round_ties_even() as usize
        }
    }
}
impl Category {
    pub fn stats(&self, unlocked: impl Fn(&str) -> bool) -> Stats {
        let mut stats = Stats {
            scenes: self.scenes.len(),
            ..Stats::default()
        };
        for scene in &self.scenes {
            let got = scene.variants.iter().filter(|v| unlocked(v)).count();
            stats.total += scene.variants.len();
            stats.unlocked += got;
            stats.unlocked_scenes += usize::from(got > 0);
        }
        stats
    }
}

#[derive(Clone, Debug)]
pub struct Catalog {
    pub categories: Vec<Category>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Viewer {
    pub category: usize,
    pub scene: usize,
    pub variant: usize,
    pub hud_visible: bool,
}

/// Equivalent to the reference's `(\d+)[a-z]\d*$` replacement for ASCII asset IDs.
pub fn scene_base(name: &str) -> &str {
    let bytes = name.as_bytes();
    let mut end = bytes.len();
    while end > 0 && bytes[end - 1].is_ascii_digit() {
        end -= 1;
    }
    if end >= 2 && bytes[end - 1].is_ascii_lowercase() && bytes[end - 2].is_ascii_digit() {
        &name[..end - 1]
    } else {
        name
    }
}
impl Catalog {
    pub fn from_metadata(metadata: &Value) -> Result<Self, String> {
        let data = metadata
            .get("GALLERY_DATA")
            .and_then(Value::as_object)
            .ok_or("Missing gallery data")?;
        let mut categories = Vec::new();
        let mut all = Vec::new();
        for (key, chinese, english) in CATEGORIES.iter().skip(1).copied() {
            let list = data
                .get(key)
                .and_then(Value::as_array)
                .ok_or_else(|| format!("Missing gallery category {key}"))?;
            let mut scenes: Vec<Scene> = Vec::new();
            for entry in list {
                let name = entry.as_str().ok_or("Invalid gallery asset ID")?;
                let base = scene_base(name);
                if let Some(scene) = scenes.iter_mut().find(|s| s.base == base) {
                    scene.variants.push(name.into());
                } else {
                    scenes.push(Scene {
                        base: base.into(),
                        variants: vec![name.into()],
                    });
                }
            }
            all.extend(scenes.iter().cloned());
            categories.push(Category {
                key,
                chinese,
                english,
                scenes,
            });
        }
        let (key, chinese, english) = CATEGORIES[0];
        categories.insert(
            0,
            Category {
                key,
                chinese,
                english,
                scenes: all,
            },
        );
        Ok(Self { categories })
    }
    pub fn category(&self, index: usize) -> &Category {
        &self.categories[index.min(self.categories.len() - 1)]
    }
    pub fn open(
        &self,
        category: usize,
        scene: usize,
        unlocked: impl Fn(&str) -> bool,
    ) -> Option<Viewer> {
        let group = self.categories.get(category)?.scenes.get(scene)?;
        let variant = group.variants.iter().position(|v| unlocked(v))?;
        Some(Viewer {
            category,
            scene,
            variant,
            hud_visible: true,
        })
    }
    pub fn current(&self, viewer: &Viewer) -> Option<&str> {
        self.categories
            .get(viewer.category)?
            .scenes
            .get(viewer.scene)?
            .variants
            .get(viewer.variant)
            .map(String::as_str)
    }
    /// Left/right follows the reference: variants first, then next unlocked scene; wraps within category.
    /// Shoulder navigation skips whole scenes and starts at that scene's first unlocked variant.
    pub fn step(
        &self,
        viewer: &mut Viewer,
        delta: i32,
        scene_only: bool,
        unlocked: impl Fn(&str) -> bool,
    ) {
        let Some(category) = self.categories.get(viewer.category) else {
            return;
        };
        let mut positions = Vec::new();
        for (s, scene) in category.scenes.iter().enumerate() {
            for (v, name) in scene.variants.iter().enumerate() {
                if unlocked(name) {
                    positions.push((s, v));
                    if scene_only {
                        break;
                    }
                }
            }
        }
        if let Some(index) = positions
            .iter()
            .position(|(s, v)| *s == viewer.scene && (scene_only || *v == viewer.variant))
        {
            let (s, v) = positions
                [(index as i64 + i64::from(delta)).rem_euclid(positions.len() as i64) as usize];
            viewer.scene = s;
            viewer.variant = v;
        }
    }
    /// Select by ordinal in the visible (unlocked) differential strip, never by hidden raw index.
    pub fn select_variant(
        &self,
        viewer: &mut Viewer,
        ordinal: usize,
        unlocked: impl Fn(&str) -> bool,
    ) -> bool {
        let Some(scene) = self
            .categories
            .get(viewer.category)
            .and_then(|c| c.scenes.get(viewer.scene))
        else {
            return false;
        };
        if let Some((index, _)) = scene
            .variants
            .iter()
            .enumerate()
            .filter(|(_, name)| unlocked(name))
            .nth(ordinal)
        {
            viewer.variant = index;
            true
        } else {
            false
        }
    }
    pub fn viewer_stats(
        &self,
        viewer: &Viewer,
        unlocked: impl Fn(&str) -> bool,
    ) -> (usize, usize, usize, usize) {
        let category = self.category(viewer.category);
        let mut scene_index = 0;
        let mut scenes = 0;
        let mut variant_index = 0;
        let mut variants = 0;
        for (s, scene) in category.scenes.iter().enumerate() {
            let count = scene.variants.iter().filter(|v| unlocked(v)).count();
            if count == 0 {
                continue;
            }
            scenes += 1;
            if s == viewer.scene {
                scene_index = scenes;
                variants = count;
                variant_index = scene
                    .variants
                    .iter()
                    .take(viewer.variant + 1)
                    .filter(|v| unlocked(v))
                    .count();
            }
        }
        (scene_index, scenes, variant_index, variants)
    }
}
