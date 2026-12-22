use crate::localized_story::{Catalogue, Language};
use crate::{ir::*, platform::Media, save, text, ui::*, vm::*};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
const SLOT_SETTLE_MS: u32 = 140;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Preferences {
    pub english: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub story_language: Option<Language>,
    pub circle_confirm: bool,
    #[serde(default)]
    pub touch_rollback: usize,
    pub font_size: i32,
    pub font: usize,
    #[serde(default = "default_tracking")]
    pub tracking: i32,
    #[serde(default = "default_line_gap")]
    pub line_gap: i32,
    #[serde(default = "default_text_effect")]
    pub reading_contrast: bool,

    pub aspect: usize,
    pub opacity: i32,
    pub cps: i32,
    pub auto_delay: i32,
    pub skip_unseen: bool,
    pub skip_choices: bool,
    pub ambient: bool,
    pub motion: bool,
    #[serde(default)]
    pub classic_wipes: bool,
    pub ctc: bool,
    pub volume: [i32; 3],
    #[serde(default)]
    pub muted: [bool; 3],
}
fn default_tracking() -> i32 {
    2
}
fn default_line_gap() -> i32 {
    16
}
fn default_text_effect() -> bool {
    true
}
impl Default for Preferences {
    fn default() -> Self {
        Self::defaults_for(cfg!(target_os = "vita"))
    }
}
impl Preferences {
    fn defaults_for(vita: bool) -> Self {
        Self {
            english: false,
            story_language: None,
            circle_confirm: false,
            touch_rollback: 0,
            font_size: 24,
            font: 3,
            tracking: default_tracking(),
            line_gap: default_line_gap(),
            reading_contrast: default_text_effect(),
            aspect: if vita { 2 } else { 0 },
            opacity: 42,
            cps: 45,
            auto_delay: 4,
            skip_unseen: false,
            skip_choices: false,
            ambient: true,
            motion: true,
            classic_wipes: false,
            ctc: true,
            volume: [80, 80, 80],
            muted: [false; 3],
        }
    }
}
#[derive(Clone)]
pub(super) enum ConfirmAction {
    New,
    Quit,
    Title,
    Save(usize),
    Load(usize),
    Delete(usize),
    Chart(usize),
    ResetSettings,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum SlotCard {
    Empty,
    Ready { chapter: String, timestamp: u64 },
    Unreadable,
}

#[derive(PartialEq, Eq)]
struct SlotStamp {
    size: u64,
    modified: Option<std::time::SystemTime>,
}

pub struct App {
    pub program: Program,
    pub vm: Vm,
    pub ui: Ui,
    pub media: Media,
    pub root: PathBuf,
    pub(crate) data: crate::pak::Data,
    pub saves: PathBuf,
    pub preferences: Preferences,
    pub status: String,
    pub quit: bool,
    pub auto: bool,
    pub skip: bool,
    pub next_at: u32,
    pub wait: Option<Event>,
    pub choices: Vec<String>,
    pub(super) data_check: crate::data_ui::DataCheck,
    slot_cards: std::cell::RefCell<std::collections::BTreeMap<usize, (SlotStamp, SlotCard)>>,
    story_overlay: crate::story_overlay::Applied,
    active_locale: Option<Catalogue>,
    locale_assets: [bool; 2],
    pub gallery: crate::gallery::Catalog,
    pub chart: crate::chart::Chart,
    pub(super) chart_node: Option<usize>,
    pub tracks: Vec<String>,
    pub viewer: Option<crate::gallery::Viewer>,
    pub track: usize,
    pub paused: bool,
    pub(super) music_session: Option<crate::music_ui::Session>,
    pub read_page: usize,
    confirm: Option<ConfirmAction>,
    pub message: String,
    last_effects: u64,
    pub(super) cursor: Option<text::Cursor>,
    pub(super) reading_layout: std::cell::RefCell<Option<crate::render::ReadingLayout>>,
    pub(super) preview_layout: std::cell::RefCell<Option<crate::render::PreviewLayout>>,
    last_tick: u32,
    paused_at: Option<u32>,
    suspended_at: Option<u32>,
    pub(super) render_error: std::cell::RefCell<Option<String>>,
    pub(super) title_art: crate::title::TitleArt,
    pub(super) viewer_origin: Option<crate::gallery::Viewer>,
    pub(super) reading_text_pc: usize,
    pub(super) reading_motion: std::cell::RefCell<crate::reading_motion::Motion>,
    pub(super) seen_busy_pages: std::cell::Cell<u16>,
    pub(super) history_rows: Vec<(usize, String)>,
    slot_direction_held: bool,
    slot_navigated_at: Option<u32>,
    pub(super) ui_motion: std::cell::RefCell<crate::ui_motion::Motion>,
}
fn read_locale(
    program: &Program,
    data: &crate::pak::Data,
    language: Language,
) -> Result<Catalogue, String> {
    let catalogue = Catalogue::load(program, data, language)?;
    if include_str!("../../vita_asset_pipeline/locale_ui_keys.txt")
        .lines()
        .any(|key| catalogue.ui(key).is_none())
    {
        return Err(format!("Incomplete {} UI catalogue", language.code()));
    }
    Ok(catalogue)
}

impl App {
    #[cfg(feature = "media")]
    pub fn new(root: PathBuf, saves: PathBuf) -> Result<Self, String> {
        Self::new_with_title_music(root, saves, true)
    }
    #[cfg(feature = "media")]
    pub(crate) fn new_with_title_music(
        root: PathBuf,
        saves: PathBuf,
        title_music: bool,
    ) -> Result<Self, String> {
        let media_root = root.clone();
        Self::open_with_media(root, saves, title_music, |data| {
            Media::with_data(media_root.to_str().ok_or("Non UTF8 path")?, data)
        })
    }
    /// Shared actual game constructor. The selected backend must supply real
    /// services; no SDL initialization or fallback is performed on native builds.
    pub fn open_with_media(
        root: PathBuf,
        saves: PathBuf,
        title_music: bool,
        create_media: impl FnOnce(&crate::pak::Data) -> Result<Media, String>,
    ) -> Result<Self, String> {
        let data =
            crate::pak::Data::open(&root).map_err(|e| format!("{}: {e}", crate::pak::NAME))?;
        let story = data
            .read("story.json", 32 * 1024 * 1024)
            .map_err(|e| format!("story.json: {e}"))?;
        let mut program = Program::from_bytes(&story).map_err(|e| format!("story.json: {e}"))?;
        drop(story);
        let story_overlay = crate::story_overlay::apply_data(&mut program, &data)?;
        std::fs::create_dir_all(&saves).map_err(|e| e.to_string())?;
        let mut preferences: Preferences = match save::read_bounded(&saves.join("preferences.json"))
        {
            Ok(bytes) => save::decode_document("preferences-v1", &bytes)
                .map_err(|err| format!("preferences.json: {err}"))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Preferences::default(),
            Err(e) => return Err(e.to_string()),
        };
        preferences.validate()?;
        let locale_assets = [Language::English, Language::Japanese]
            .map(|language| language.asset().is_some_and(|file| data.has(file)));
        let mut active_locale = None;
        let mut status = String::new();
        if let Some(language) = preferences
            .story_language
            .filter(|lang| *lang != Language::Chinese)
        {
            let result = read_locale(&program, &data, language)
                .and_then(|next| Catalogue::replace(&mut program, &mut active_locale, Some(next)));
            if let Err(error) = result {
                crate::diagnostic_log::write(
                    crate::diagnostic_log::Level::Warn,
                    format_args!("LOCALE {} unavailable: {error}", language.code()),
                );
                let warning = "語言包無法載入，已使用中文劇情";
                status = crate::localized_ui::lookup(language, warning)
                    .unwrap_or(warning)
                    .into();
                preferences.story_language = Some(Language::Chinese);
                preferences.english = false;
            }
        }
        if let Some(language) = preferences.story_language {
            preferences.english = language == Language::English;
        }
        let mut vm = Vm::new(&program, "start")?;
        match save::read_bounded(&saves.join("global.json")) {
            Ok(bytes) => {
                vm.global = save::decode_document(&program.source_id, &bytes)
                    .map_err(|err| format!("global.json: {err}"))?
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => (),
            Err(err) => return Err(format!("global.json: {err}")),
        }
        let gallery = crate::gallery::Catalog::from_metadata(&program.metadata)?;
        let chart = crate::chart::Chart::from_metadata(&program.metadata)?;
        let tracks = (1..=10).map(|i| format!("{i:02}")).collect();
        let title_art = crate::title::TitleArt::new(&data);
        let media = create_media(&data)?;
        let mut app = Self {
            program,
            vm,
            ui: Ui::default(),
            media,
            root,
            data,
            saves,
            preferences,
            status,
            quit: false,
            auto: false,
            skip: false,
            next_at: 0,
            wait: None,
            choices: Vec::new(),
            data_check: Default::default(),
            slot_cards: Default::default(),
            story_overlay,
            active_locale,
            locale_assets,
            gallery,
            chart,
            chart_node: None,
            tracks,
            viewer: None,
            track: 0,
            paused: false,
            music_session: None,
            read_page: 0,
            confirm: None,
            message: String::new(),
            last_effects: 0,
            cursor: None,
            reading_layout: std::cell::RefCell::new(None),
            preview_layout: Default::default(),
            last_tick: 0,
            paused_at: None,
            suspended_at: None,
            render_error: std::cell::RefCell::new(None),
            title_art,
            viewer_origin: None,
            reading_text_pc: 0,
            reading_motion: Default::default(),
            seen_busy_pages: Default::default(),
            history_rows: Vec::new(),
            slot_direction_held: false,
            slot_navigated_at: None,
            ui_motion: Default::default(),
        };
        app.apply_preferences();
        if title_music {
            app.start_title_music();
        }
        Ok(app)
    }
    pub(super) fn tr<'a>(&'a self, zh: &'a str, en: &'a str) -> &'a str {
        if let Some(value) = self.active_locale.as_ref().and_then(|locale| locale.ui(zh)) {
            value
        } else if self.story_language() == Language::Japanese {
            crate::localized_ui::lookup(Language::Japanese, zh).unwrap_or(zh)
        } else if self.preferences.english {
            en
        } else {
            zh
        }
    }
    pub fn story_language(&self) -> Language {
        self.active_locale
            .as_ref()
            .map_or(Language::Chinese, Catalogue::language)
    }
    pub(super) fn ui_language(&self) -> Language {
        if self.preferences.english {
            Language::English
        } else {
            self.story_language()
        }
    }
    pub(super) fn locale_options(&self) -> bool {
        self.locale_assets.iter().any(|&installed| installed)
    }
    pub(super) fn change_story_language(&mut self, delta: i32) -> Result<(), String> {
        if self.ui.reading_context() {
            self.status = self.language_hint().into();
            return Ok(());
        }
        let available = [Language::Chinese, Language::English, Language::Japanese];
        let current = available
            .iter()
            .position(|&language| language == self.story_language())
            .unwrap_or(0);
        let next = (1..available.len())
            .map(|offset| {
                (current as i32 + offset as i32 * delta.signum()).rem_euclid(available.len() as i32)
                    as usize
            })
            .find(|&i| i != current && (i == 0 || self.locale_assets[i - 1]));
        let Some(next) = next else { return Ok(()) };
        let language = available[next];
        self.present_busy(self.tr("切換中…", "Switching…"))?;
        let catalogue = if language == Language::Chinese {
            None
        } else {
            match read_locale(&self.program, &self.data, language) {
                Ok(catalogue) => Some(catalogue),
                Err(error) => {
                    crate::diagnostic_log::write(
                        crate::diagnostic_log::Level::Warn,
                        format_args!("LOCALE {} rejected: {error}", language.code()),
                    );
                    self.status = self
                        .tr(
                            "語言包缺失、不完整或不相容",
                            "Language pack missing, incomplete or incompatible",
                        )
                        .into();
                    return Ok(());
                }
            }
        };
        // On the title side there is no live reading cursor to migrate. Keep
        // unlocks, but never mix a prior language's history with the new one.
        let mut vm = Vm::new(&self.program, "start")?;
        Catalogue::replace(&mut self.program, &mut self.active_locale, catalogue)?;
        vm.global = std::mem::take(&mut self.vm.global);
        self.vm = vm;
        self.cursor = None;
        self.wait = None;
        self.choices.clear();
        self.read_page = 0;
        self.history_rows.clear();
        self.reading_layout.get_mut().take();
        self.slot_cards.get_mut().clear();
        self.preferences.story_language = Some(language);
        self.preferences.english = language == Language::English;
        self.apply_preferences();
        self.status = self
            .tr("已切換介面與劇情", "Interface and story language changed")
            .into();
        self.persist()
    }
    pub(super) fn apply_preferences(&mut self) {
        self.vm.global.vars.insert(
            "persistent.ui_lang".into(),
            Value::Text(
                if self.story_language() == Language::Japanese {
                    "ja"
                } else if self.preferences.english {
                    "en"
                } else {
                    "zh"
                }
                .into(),
            ),
        );
        self.vm.global.vars.insert(
            "persistent.enable_cinematic_motion".into(),
            Value::Bool(self.preferences.motion),
        );
        self.vm.global.vars.insert(
            "persistent.enable_ambient_lighting".into(),
            Value::Bool(self.preferences.ambient),
        );
        self.media.audio(
            0,
            if self.preferences.muted[0] || self.preferences.muted[1] {
                0.0
            } else {
                (self.preferences.volume[0] * self.preferences.volume[1]) as f64 / 10000.0
            },
        );
        self.media.audio(
            1,
            if self.preferences.muted[0] || self.preferences.muted[2] {
                0.0
            } else {
                (self.preferences.volume[0] * self.preferences.volume[2]) as f64 / 10000.0
            },
        );
    }
    pub(super) fn persist(&mut self) -> Result<(), String> {
        save::write_atomic(
            &self.saves.join("preferences.json"),
            &save::encode_document("preferences-v1", &self.preferences)?,
        )?;
        save::write_atomic(
            &self.saves.join("global.json"),
            &save::encode_document(&self.program.source_id, &self.vm.global)?,
        )
    }
    pub(super) fn path(&self, relative: &str) -> String {
        if self.data.packed() {
            self.data.media_path(relative)
        } else {
            self.root.join(relative).to_string_lossy().into_owned()
        }
    }
    pub(crate) fn has_asset(&self, relative: &str) -> bool {
        if self.data.packed() {
            self.data.has(relative)
        } else {
            self.root.join(relative).is_file()
        }
    }
    pub(super) fn audio_path(&self, id: &str) -> Option<String> {
        if !self.data.packed() {
            return crate::audio::resolve(&self.root, id)
                .and_then(|p| p.to_str().map(str::to_owned));
        }
        crate::audio::resolve_data(&self.data, id)
    }
    pub fn start_title_music(&mut self) {
        self.music_session = None;
        self.media.audio(5, 0.0);
        let _ = self.media.ambient_fade("", 0);
        // Silence the previous scene even when the optional title asset is absent.
        let _ = self.media.music("", 0);
        self.paused = false;
        self.apply_loop(true, Some("08"), 180, None);
    }
    fn enter_title(&mut self) {
        self.ui.reset(Page::Title);
        self.start_title_music();
    }
    fn audio_warning(&mut self, file: &str, reason: &str) {
        let display = Path::new(file)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(file);
        crate::diagnostic_log::write(
            crate::diagnostic_log::Level::Warn,
            format_args!("AUDIO optional {file}: {reason}"),
        );
        eprintln!("Optional audio {file}: {reason}");
        self.status = format!(
            "{}: {display}",
            self.tr("略過無法播放的音訊", "Optional audio skipped")
        );
    }
    fn apply_loop(
        &mut self,
        music: bool,
        id: Option<&str>,
        fade: u32,
        position: Option<f64>,
    ) -> bool {
        let path = match id {
            Some(id) => match self.audio_path(id) {
                Some(path) => path,
                None => {
                    self.audio_warning(id, "missing from local data");
                    return false;
                }
            },
            None => String::new(),
        };
        let result = if music {
            self.media.music(&path, fade as i32)
        } else {
            self.media.ambient_fade(&path, fade)
        };
        if let Err(error) = result {
            self.audio_warning(&path, &error);
            return false;
        }
        if let Some(position) = position.filter(|_| id.is_some()) {
            let result = if music {
                self.media.seek_music(position)
            } else {
                self.media.seek_ambient(position)
            };
            if let Err(error) = result {
                self.audio_warning(&path, &error);
            }
        }
        true
    }
    fn sync_audio(&mut self, previous: Option<&Audio>) {
        let requested = self.vm.state.audio.clone();
        if !self.apply_loop(
            true,
            requested.music.as_deref(),
            requested.music_fade_ms,
            None,
        ) {
            let kept = previous.filter(|_| self.media.music_active());
            self.vm.state.audio.music = kept.and_then(|a| a.music.clone());
            self.vm.state.audio.music_fade_ms = kept.map_or(0, |a| a.music_fade_ms);
            self.vm.state.audio.music_position = kept.and_then(|a| a.music_position);
        }
        if !self.apply_loop(
            false,
            requested.ambient.as_deref(),
            requested.ambient_fade_ms,
            None,
        ) {
            let kept = previous.filter(|_| self.media.ambient_active());
            self.vm.state.audio.ambient = kept.and_then(|a| a.ambient.clone());
            self.vm.state.audio.ambient_fade_ms = kept.map_or(0, |a| a.ambient_fade_ms);
            self.vm.state.audio.ambient_position = kept.and_then(|a| a.ambient_position);
        }
        if requested.effects.is_empty() {
            self.media.audio(5, 0.0);
        }
        let new = requested
            .serial
            .saturating_sub(self.last_effects)
            .min(requested.effects.len() as u64) as usize;
        for id in requested.effects.iter().skip(requested.effects.len() - new) {
            if let Some(path) = self.audio_path(id) {
                if let Err(error) = self.media.effect(&path) {
                    self.audio_warning(&path, &error);
                }
            } else {
                self.audio_warning(id, "missing from local data");
            }
        }
        self.last_effects = requested.serial;
    }
    fn capture_audio_position(&mut self) {
        let music = self.media.music_position();
        let ambient = self.media.ambient_position();
        self.vm.state.audio.music_position = self
            .vm
            .state
            .audio
            .music
            .as_ref()
            .filter(|id| self.audio_path(id).is_some())
            .and_then(|_| (music.is_finite() && music >= 0.0).then_some(music));
        self.vm.state.audio.ambient_position = self
            .vm
            .state
            .audio
            .ambient
            .as_ref()
            .filter(|id| self.audio_path(id).is_some())
            .and_then(|_| (ambient.is_finite() && ambient >= 0.0).then_some(ambient));
    }
    fn restore_audio(&mut self) {
        let audio = self.vm.state.audio.clone();
        self.media.audio(5, 0.0);
        self.last_effects = audio.serial;
        // Loading must not keep unrelated audio from the old scene or music room.
        // Restore channels independently so a bad resource on one cannot block the other.
        self.apply_loop(true, None, 0, None);
        self.apply_loop(false, None, 0, None);
        if !self.apply_loop(true, audio.music.as_deref(), 0, audio.music_position) {
            self.vm.state.audio.music = None;
            self.vm.state.audio.music_position = None;
        }
        if !self.apply_loop(false, audio.ambient.as_deref(), 0, audio.ambient_position) {
            self.vm.state.audio.ambient = None;
            self.vm.state.audio.ambient_position = None;
        }
        self.capture_audio_position();
    }
    fn reading_clock(&self) -> u32 {
        self.paused_at
            .or(self.suspended_at)
            .unwrap_or_else(|| self.media.ticks())
    }

    pub(super) fn phase_badge_alpha(&self) -> u8 {
        if self.vm.state.stage.phase.is_none() || !self.preferences.motion {
            return 255;
        }
        if let Some(Event::Wait(Some(seconds))) = self.wait {
            let remaining = self.next_at.saturating_sub(self.reading_clock());
            let elapsed = ((seconds * 1000.0) as u32).saturating_sub(remaining);
            let p = (f64::from(elapsed) / 550.0).clamp(0.0, 1.0);
            return (255.0 * ((1.0 - p) * std::f64::consts::FRAC_PI_2).cos()).round() as u8;
        }
        255
    }

    pub fn advance(&mut self) -> Result<(), String> {
        use crate::render::NvlPage;
        let mut presented_badge = self.phase_badge_alpha();
        let dialogue = self.vm.state.page.clone();
        let mut presented_nvl = NvlPage {
            source: &dialogue,
            index: self.read_page,
        };
        self.cursor = None;
        self.wait = None;
        self.choices.clear();
        // advance starts at an interaction boundary (or a fresh/restored run).
        // VM stage mutations are immediate, but waitdisp must not replace the
        // previous interaction's scene before the next transition captures it.
        let mut presented = self.vm.state.stage.clone();
        let mut previous_audio = self.vm.state.audio.clone();
        for _ in 0..10000 {
            let event = self.vm.run(&self.program)?;
            match event {
                Event::Text(ref raw) => {
                    self.reading_text_pc = self.vm.state.pc;
                    self.capture_audio_position();
                    if let Some(snapshot) = self.vm.history.back_mut() {
                        snapshot.audio = self.vm.state.audio.clone();
                    }
                    self.cursor = Some(text::Cursor::new(raw)?);
                    self.read_page = self.first_latest_page()?;
                    self.next_at = self.media.ticks() + self.preferences.auto_delay as u32 * 1000;
                    self.wait = Some(event);
                    return Ok(());
                }
                Event::Choice(_) => {
                    self.capture_audio_position();
                    if let Some(snapshot) = self.vm.history.back_mut() {
                        snapshot.audio = self.vm.state.audio.clone();
                    }
                    self.read_page = self.reading_page_count()?.saturating_sub(1);
                    self.choices = self.display_choices()?;
                    if !self.preferences.skip_choices {
                        self.skip = false;
                    }
                    self.ui.focus = 0;
                    self.wait = Some(Event::Choice(self.choices.clone()));
                    return Ok(());
                }
                Event::Wait(seconds) => {
                    self.read_page = self.reading_page_count()?.saturating_sub(1);
                    self.next_at =
                        self.media.ticks() + (seconds.unwrap_or(0.0).max(0.0) * 1000.0) as u32;
                    self.wait = Some(Event::Wait(seconds));
                    return Ok(());
                }
                Event::Audio => {
                    self.sync_audio(Some(&previous_audio));
                    previous_audio = self.vm.state.audio.clone();
                }
                Event::Stage => {
                    let current = &self.vm.state.stage;
                    if !current.transition.is_empty() && current.transition != "waitdisp" {
                        let current_nvl = NvlPage {
                            source: &self.vm.state.page,
                            index: self.read_page,
                        };
                        self.stage_transition(
                            &presented,
                            current,
                            (presented_badge, 255),
                            (presented_nvl, current_nvl),
                        )?;
                        if current_nvl.source.is_empty() {
                            presented_nvl = NvlPage::default();
                        }
                        presented.clone_from(current);
                        presented_badge = 255;
                    }
                }
                Event::Phase => {
                    self.resolve_phase_background();
                    let current = &self.vm.state.stage;
                    self.phase_entry(&presented, current, presented_badge, presented_nvl)?;
                    presented_nvl = NvlPage::default();
                    presented.clone_from(current);
                    presented_badge = 0;
                }
                Event::Effect(name) => {
                    let current = &self.vm.state.stage;
                    let current_nvl = NvlPage {
                        source: &self.vm.state.page,
                        index: self.read_page,
                    };
                    if self.visual_effect(
                        &name,
                        &presented,
                        current,
                        (presented_nvl, current_nvl),
                    )? {
                        if current_nvl.source.is_empty() {
                            presented_nvl = NvlPage::default();
                        }
                        presented.clone_from(current);
                    }
                }
                Event::End => {
                    if self.vm.get("_native_chart_scene").truth() {
                        self.vm.state.audio = Audio::default();
                        self.vm.state.stage = Stage {
                            kind: "solid".into(),
                            name: "#0a2a64".into(),
                            ..Stage::default()
                        };
                        self.vm
                            .state
                            .vars
                            .insert("current_fc_node_id".into(), Value::Null);
                        self.vm
                            .state
                            .vars
                            .insert("_native_chart_scene".into(), Value::Bool(false));
                        self.last_effects = 0;
                        self.sync_audio(None);
                    }
                    self.enter_title();
                    self.persist()?;
                    self.wait = Some(Event::End);
                    return Ok(());
                }
            }
        }
        Err("App event budget exceeded".into())
    }
    fn resolve_phase_background(&mut self) {
        let stage = &self.vm.state.stage;
        let name = &stage.name;
        let valid =
            !name.is_empty() && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_');
        let has = |kind| valid && self.has_asset(&format!("images/{kind}/{name}.png"));
        let kind = if stage.kind == "cg" && has("cg") {
            "cg"
        } else if has("bg") {
            "bg"
        } else {
            "solid"
        };
        if kind == "cg" || (kind == "bg" && name.starts_with("cmo_")) {
            self.vm.global.seen_cgs.insert(name.clone());
        }
        let stage = &mut self.vm.state.stage;
        stage.kind = kind.into();
        if kind == "solid" {
            stage.name = "#000000".into();
            stage.transition = "crossfade_fst".into();
        }
    }

    fn begin(&mut self, label: &str, preset: Option<&serde_json::Value>) -> Result<(), String> {
        self.present_busy(self.tr("切換中…", "Switching…"))?;
        self.reading_motion.borrow_mut().reset();
        let global = self.vm.global.clone();
        self.vm = Vm::new(&self.program, label)?;
        self.vm.global = global;
        if let Some(map) = preset.and_then(|v| v.as_object()) {
            for (k, v) in map {
                self.vm.state.vars.insert(
                    k.clone(),
                    serde_json::from_value(v.clone()).map_err(|e| e.to_string())?,
                );
            }
        }
        self.ui.reset(Page::Reading);
        self.paused_at = None;
        self.last_tick = self.media.ticks();
        self.auto = false;
        self.skip = false;
        self.last_effects = 0;
        self.sync_audio(None);
        self.advance()
    }
    pub(super) fn confirmation_copy(&self) -> (&str, &str, &str) {
        let (detail, action) = match self.confirm.as_ref() {
            Some(ConfirmAction::New) => (
                self.tr(
                    "舊的記憶依然保存在存檔裏。",
                    "Your existing saves will be kept.",
                ),
                self.tr("開始遊戲", "Start game"),
            ),
            Some(ConfirmAction::Load(_)) => (
                self.tr("回到這個存檔的進度。", "Resume from this save."),
                self.tr("讀取存檔", "Load save"),
            ),
            Some(ConfirmAction::Save(_)) => (
                self.tr(
                    "此欄位的舊進度將被取代。",
                    "This replaces the previous save in this slot.",
                ),
                self.tr("覆蓋存檔", "Overwrite"),
            ),
            Some(ConfirmAction::Delete(_)) => (
                self.tr("刪除後無法復原。", "This cannot be undone."),
                self.tr("刪除", "Delete"),
            ),
            _ => ("", self.tr("確認", "Confirm")),
        };
        (&self.message, detail, action)
    }
    fn ask_load(&mut self, id: usize) {
        let message = if id == 0 {
            self.tr("讀取快捷存檔？", "Load quick save?").into()
        } else {
            self.tr("讀取存檔 %slot%？", "Load slot %slot%?")
                .replace("%slot%", &id.to_string())
        };
        self.ask(ConfirmAction::Load(id), message);
    }
    pub(super) fn ask(&mut self, action: ConfirmAction, message: String) {
        self.confirm = Some(action);
        self.message = message;
        self.ui.open(Page::Confirm)
    }
    fn language_save_path(&self, name: &str) -> PathBuf {
        if let Some(locale) = &self.active_locale {
            self.saves.join(format!(
                "{}-{}-{name}",
                locale.language().code(),
                locale.edition()
            ))
        } else {
            self.saves.join(name)
        }
    }
    pub(super) fn slot(&self, id: usize) -> PathBuf {
        if id == 0 {
            self.language_save_path("quick.json")
        } else {
            self.language_save_path(&format!("slot-{id:03}.json"))
        }
    }
    pub(super) fn slot_thumb(&self, id: usize) -> PathBuf {
        self.language_save_path(&format!("slot-{id:03}.png"))
    }
    pub(super) fn slot_card(&self, id: usize) -> SlotCard {
        let path = self.slot(id);
        let stamp = match path.metadata() {
            Ok(m) if m.is_file() => SlotStamp {
                size: m.len(),
                modified: m.modified().ok(),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                self.slot_cards.borrow_mut().remove(&id);
                return SlotCard::Empty;
            }
            _ => return SlotCard::Unreadable,
        };
        if let Some((cached, card)) = self.slot_cards.borrow().get(&id) {
            if cached == &stamp {
                return card.clone();
            }
        }
        let card = match save::read_slot(&self.program, &path) {
            Ok(save) => SlotCard::Ready {
                chapter: save.chapter,
                timestamp: save.timestamp,
            },
            Err(_) => SlotCard::Unreadable,
        };
        // A filesystem without mtime still invalidates on size changes, explicit writes,
        // entering the menu, and a fresh attempted load.
        self.slot_cards
            .borrow_mut()
            .insert(id, (stamp, card.clone()));
        card
    }

    fn save_slot(&mut self, id: usize) -> Result<(), String> {
        self.present_busy(self.tr("存檔中…", "Saving…"))?;
        self.capture_audio_position();
        let reading = save::ReadingState {
            cursor: self.cursor.clone(),
            interaction: self.wait.clone(),
            remaining_ms: self.next_at.saturating_sub(self.reading_clock()),
            display_page: self.read_page,
        };
        let chapter = self.vm.get("save_name").text();
        let bytes = save::encode_session(
            &self.program,
            &self.vm.state,
            &self.vm.history,
            if chapter.is_empty() {
                &self.vm.state.label
            } else {
                &chapter
            },
            Some(reading),
        )?;
        save::write_atomic(&self.slot(id), &bytes)?;
        self.slot_cards.get_mut().remove(&id);
        let thumb_page = self.ui.page;
        self.ui.page = Page::Reading;
        // A save thumbnail depicts the story, not the outgoing menu blend.
        self.reading_motion.borrow_mut().reset();
        let result = self.render_content(self.media.ticks()).and_then(|()| {
            self.media
                .screenshot(&self.slot_thumb(id).to_string_lossy())
        });
        self.ui.page = thumb_page;
        result?;
        self.persist()?;
        self.status = if id == 0 {
            self.tr("已快捷存檔", "Quick save complete").into()
        } else {
            format!("{} {id:03}", self.tr("已保存", "Saved slot"))
        };
        Ok(())
    }
    fn load_slot(&mut self, id: usize) -> Result<(), String> {
        self.present_busy(self.tr("讀檔中…", "Loading…"))?;
        let saved = match save::read_slot(&self.program, &self.slot(id)) {
            Ok(saved) => saved,
            Err(reason) => {
                self.slot_cards.get_mut().remove(&id);
                let slot = if id == 0 {
                    self.tr("快捷存檔位", "Quick slot").into()
                } else {
                    format!("{id:03}")
                };
                self.status = format!(
                    "{} {slot}: {reason}",
                    self.tr("無法讀取存檔", "Cannot load save")
                );
                return Ok(());
            }
        };
        // A successful load replaces the scene; never later restore a stale audition snapshot.
        self.music_session = None;
        self.vm.restore_with_history(saved.state, saved.history);
        self.restore_interaction(saved.reading)?;
        self.status.clear();
        self.restore_audio();
        Ok(())
    }
    fn display_choices(&self) -> Result<Vec<String>, String> {
        let pc = self.vm.state.pending_choice.ok_or("No active choice")?;
        Ok(self
            .vm
            .choices(&self.program)?
            .into_iter()
            .map(|(item, original)| {
                if self.active_locale.is_some() {
                    original
                } else {
                    self.story_overlay
                        .caption(pc, item)
                        .map_or(original, str::to_owned)
                }
            })
            .collect())
    }

    fn restore_interaction(&mut self, reading: Option<save::ReadingState>) -> Result<(), String> {
        self.reading_motion.borrow_mut().reset();
        self.reading_text_pc = self.vm.state.pc;
        self.ui.reset(Page::Reading);
        self.paused_at = None;
        self.last_tick = self.media.ticks();
        self.choices.clear();
        self.auto = false;
        self.skip = false;
        self.cursor = None;
        self.read_page = 0;
        self.wait = Some(Event::Text(
            self.vm.state.page.last().cloned().unwrap_or_default(),
        ));
        self.read_page = self.reading_page_count()?.saturating_sub(1);
        if let Some(saved) = reading {
            self.cursor = saved.cursor;
            self.wait = saved.interaction;
            self.read_page = saved.display_page.min(self.read_page);
            self.next_at = self.media.ticks().saturating_add(saved.remaining_ms);
        }
        if self.vm.state.pending_choice.is_some() {
            self.choices = self.display_choices()?;
            self.wait = Some(Event::Choice(self.choices.clone()));
        }
        Ok(())
    }
    fn confirm(&mut self) -> Result<(), String> {
        let action = self.confirm.take().ok_or("No confirmation")?;
        self.ui.back();
        match action {
            ConfirmAction::New => self.begin("start", None)?,
            ConfirmAction::Quit => {
                self.persist()?;
                self.quit = true
            }
            ConfirmAction::Title => {
                self.persist()?;
                self.enter_title();
            }
            ConfirmAction::Save(id) => self.save_slot(id)?,
            ConfirmAction::Load(id) => self.load_slot(id)?,
            ConfirmAction::Delete(id) => {
                std::fs::remove_file(self.slot(id)).map_err(|e| e.to_string())?;
                self.slot_cards.get_mut().remove(&id);
                let thumb = self.slot_thumb(id);
                if thumb.exists() {
                    std::fs::remove_file(thumb).map_err(|e| e.to_string())?;
                }
            }
            ConfirmAction::Chart(i) => {
                if !self.chart.unlocked(i, &self.program, &self.vm) {
                    self.status = self
                        .tr("此節點尚未解鎖或資料缺失", "Node locked or unavailable")
                        .into();
                    return Ok(());
                }
                let node = self.chart.nodes[i].clone();
                let mut preset = node.preset.clone();
                preset.insert("current_fc_node_id".into(), Value::Text(node.id));
                preset.insert(
                    "_native_chart_scene".into(),
                    Value::Bool(node.mode == "scene"),
                );
                let preset = serde_json::to_value(preset).map_err(|e| e.to_string())?;
                self.begin(&node.branch_label, Some(&preset))?;
            }
            ConfirmAction::ResetSettings => {
                let language = self.preferences.story_language;
                let english = self.preferences.english;
                let defaults = Preferences::default();
                self.notify_font_change(defaults.font)?;
                self.preferences = defaults;
                self.preferences.story_language = language;
                self.preferences.english = english;
                self.apply_preferences();
                self.persist()?;
            }
        }
        Ok(())
    }
    pub(super) fn title_labels(&self) -> Vec<String> {
        [
            self.tr("繼續遊戲", "Continue"),
            self.tr("開始遊戲", "New game"),
            self.tr("讀取存檔", "Load"),
            self.tr("物語圖譜", "Flowchart"),
            self.tr("繪畫鑑賞", "Gallery"),
            self.tr("音樂鑑賞", "Sound test"),
            self.tr("選項設置", "Settings"),
            self.tr("結束遊戲", "Quit"),
        ]
        .iter()
        .map(|s| s.to_string())
        .collect()
    }
    pub fn touch_rollback(&self, x: i32) -> bool {
        self.ui.page == Page::Reading
            && self.choices.is_empty()
            && matches!(
                (self.preferences.touch_rollback, x),
                (1, 0..=95) | (2, 864..=959)
            )
    }
    pub(super) fn rollback_reading(&mut self) -> Result<(), String> {
        if self.ui.page != Page::Reading || !self.choices.is_empty() {
            return Ok(());
        }
        if self.vm.history.len() < 2 {
            self.status = self.tr("沒有更早的履歷", "No earlier history").into();
            return Ok(());
        }
        self.vm.rollback()?;
        self.restore_interaction(None)?;
        self.restore_audio();
        self.status.clear();
        Ok(())
    }

    fn slot_action_context(&self) -> bool {
        matches!(self.ui.page, Page::Save | Page::Load)
            || (self.ui.page == Page::Confirm
                && matches!(
                    self.confirm,
                    Some(
                        ConfirmAction::Save(_) | ConfirmAction::Load(_) | ConfirmAction::Delete(_)
                    )
                ))
    }
    pub(super) fn slot_actions_locked(&self, now: u32) -> bool {
        self.slot_action_context()
            && (self.slot_direction_held
                || self
                    .slot_navigated_at
                    .is_some_and(|t| now.wrapping_sub(t) < SLOT_SETTLE_MS))
    }
    // The header is a focus zone, not another index in the content list. Keep
    // the selected slot, song, node or history row intact while navigating it.
    fn header_input(&mut self, input: Input) -> Option<Input> {
        let page = self.ui.page;
        if !crate::fusion_style::interior(page) {
            return Some(input);
        }
        let tabbed = matches!(
            page,
            Page::Settings | Page::Gallery | Page::Chart | Page::ChartDetail | Page::Affection
        );
        match (self.ui.focus_zone, input) {
            (FocusZone::Back, Input::Confirm) => return Some(Input::Back),
            (FocusZone::Back, Input::Down) => {
                self.ui.focus_zone = if tabbed {
                    FocusZone::Tabs
                } else {
                    FocusZone::Content
                };
            }
            (FocusZone::Back, Input::L | Input::R) => {
                if tabbed {
                    self.ui.focus_zone = FocusZone::Tabs;
                } else if matches!(page, Page::Save | Page::Load | Page::Music | Page::Data) {
                    self.ui.focus_zone = FocusZone::Content;
                }
                return Some(input);
            }
            (FocusZone::Back, Input::Back | Input::Start | Input::Quit) => return Some(input),
            (FocusZone::Back, _) => {}
            (FocusZone::Tabs, Input::Up) => self.ui.focus_zone = FocusZone::Back,
            (FocusZone::Tabs, Input::Down | Input::Confirm) => {
                if !(page == Page::Settings && self.ui.tab == SETTINGS_ABOUT_TAB
                    || page == Page::Gallery
                        && self.gallery.category(self.ui.tab).scenes.is_empty())
                {
                    self.ui.focus_zone = FocusZone::Content;
                }
            }
            (FocusZone::Tabs, Input::Left) => return Some(Input::L),
            (FocusZone::Tabs, Input::Right) => return Some(Input::R),
            (FocusZone::Content, Input::Up) => {
                let top = match page {
                    Page::Save | Page::Load => self.ui.focus < 2,
                    Page::Gallery => self.ui.focus % GALLERY_PAGE_SIZE < GALLERY_COLUMNS,
                    Page::Music => matches!(self.ui.focus, 0 | 14),
                    Page::Affection if self.ui.tab == 0 => true,
                    Page::Help | Page::About => true,
                    // The chart uses visual rows rather than node index order.
                    Page::Chart => return Some(input),
                    _ => self.ui.focus == 0,
                };
                if !top {
                    return Some(input);
                }
                self.ui.focus_zone = if tabbed {
                    FocusZone::Tabs
                } else {
                    FocusZone::Back
                };
            }
            _ => return Some(input),
        }
        None
    }
    pub fn input(&mut self, input: Input) -> Result<(), String> {
        // Map confirm on the arrow before the slot lock and page-specific actions.
        // Returning never reads, writes or deletes a slot, even during settling.
        self.status.clear();
        if matches!(self.ui.page, Page::Save | Page::Load)
            && matches!(input, Input::Up | Input::Down)
        {
            self.slot_navigated_at = Some(self.media.ticks());
        }
        let Some(input) = self.header_input(input) else {
            return Ok(());
        };
        if self.slot_action_context() {
            let now = self.media.ticks();
            if self.slot_actions_locked(now)
                && matches!(
                    input,
                    Input::Confirm | Input::QuickLoad | Input::QuickSave | Input::History
                )
            {
                return Ok(());
            }
        }
        if self.ui.page == Page::Data && self.data_input(input) {
            return Ok(());
        }
        let before = self.ui.page;
        let count = self.label_count();
        match input {
            Input::Rollback => self.rollback_reading()?,
            Input::SwipeRight
                if self.ui.page == Page::Reading && self.preferences.touch_rollback != 0 =>
            {
                self.rollback_reading()?
            }
            Input::SwipeRight => (),
            Input::Quit => self.ask(
                ConfirmAction::Quit,
                self.tr("結束遊戲？", "Quit the game?").into(),
            ),
            Input::Start => {
                if self.ui.page == Page::Reading {
                    self.ui.open(Page::Pause)
                } else if self.ui.page == Page::Pause {
                    self.ui.back()
                }
            }
            Input::Back => {
                if self.ui.page == Page::Reading {
                    self.ui.open(Page::Pause)
                } else if self.ui.page == Page::Title {
                    self.ask(ConfirmAction::Quit, self.tr("結束遊戲？", "Quit?").into())
                } else {
                    if self.ui.page == Page::Music {
                        self.leave_music();
                    }
                    self.ui.back();
                    if self.ui.page == Page::Title {
                        let theme = self.audio_path("08");
                        if before == Page::Music
                            || self.media.music_path() != theme
                            || self.media.music_paused()
                        {
                            self.start_title_music();
                        }
                    }
                }
            }
            Input::Up | Input::Down if self.ui.page == Page::Settings => {
                self.settings_vertical(input)
            }
            Input::Up | Input::Down if self.ui.page == Page::Gallery => {
                self.gallery_vertical(input)
            }
            Input::Up | Input::Down if self.ui.page == Page::Music => self.music_vertical(input),
            Input::Up | Input::Down => {
                let n = if self.ui.page == Page::Reading {
                    self.choices.len()
                } else {
                    count
                };
                if self.ui.page == Page::Chart {
                    self.chart_move_row(input == Input::Down);
                } else if self.ui.page == Page::Viewer {
                    if let Some(viewer) = self.viewer {
                        let (_, _, index, total) = self
                            .gallery
                            .viewer_stats(&viewer, |name| self.gallery_unlocked(name));
                        if total > 0 {
                            let delta = if input == Input::Down { 1 } else { -1 };
                            let next = (index as i32 - 1 + delta).rem_euclid(total as i32) as usize;
                            self.select_gallery_variant(next);
                        }
                    }
                } else if self.ui.page == Page::Title {
                    self.ui.focus ^= 4;
                } else if matches!(self.ui.page, Page::Save | Page::Load) {
                    self.ui.focus = match (self.ui.focus, input) {
                        (QUICK_SLOT_FOCUS, Input::Down) => 0,
                        (QUICK_SLOT_FOCUS, _) => 2,
                        (0 | 1, Input::Down) => self.ui.focus + 2,
                        (2 | 3, Input::Up) => self.ui.focus - 2,
                        _ => QUICK_SLOT_FOCUS,
                    };
                } else {
                    self.ui.input(input, n);
                }
            }
            Input::L | Input::R => {
                let d = if input == Input::L { -1 } else { 1 };
                match self.ui.page {
                    Page::Settings => self.step_settings_tab(d),
                    Page::Save | Page::Load => {
                        self.ui.slot_page = (self.ui.slot_page as i32 + d).rem_euclid(25) as usize;
                    }
                    Page::Gallery => {
                        self.step_gallery_tab(d);
                        if self.ui.focus_zone != FocusZone::Tabs {
                            self.ui.focus_zone = FocusZone::Content;
                        }
                    }
                    Page::Chart => {
                        let order = crate::chart_canvas::FILTER_ORDER;
                        let i = order
                            .iter()
                            .position(|&tab| tab == self.ui.tab)
                            .unwrap_or(0);
                        self.ui.tab = order[(i as i32 + d).rem_euclid(order.len() as i32) as usize];
                        self.ui.focus = 0;
                    }
                    Page::Affection => {
                        self.ui.tab ^= 1;
                        self.ui.focus = 0;
                    }
                    Page::ChartDetail => {
                        self.ui.tab = (self.ui.tab as i32 + d).rem_euclid(3) as usize;
                        self.ui.focus = 0;
                    }
                    Page::Reading if self.choices.is_empty() => {
                        if d < 0 {
                            self.read_page = self
                                .read_page
                                .min(self.reading_page_count()?.saturating_sub(1))
                                .saturating_sub(1);
                        } else {
                            self.reading_next_screen()?;
                        }
                    }
                    Page::Music => {
                        self.ui.focus = if self.ui.focus < 10 { 10 } else { self.track };
                        self.ui.focus_zone = FocusZone::Content;
                    }
                    Page::Title => self.ui.open(Page::Extras),
                    Page::Viewer => self.viewer_move(d, true),
                    _ => {}
                }
            }
            Input::Left | Input::Right => {
                let d = if input == Input::Left { -1 } else { 1 };
                match self.ui.page {
                    Page::Title => {
                        self.ui.focus = self.ui.focus / 4 * 4
                            + (self.ui.focus as i32 % 4 + d).rem_euclid(4) as usize;
                    }
                    Page::Confirm => self.ui.focus = usize::from(d < 0),
                    Page::Settings => self.setting_adjust(d)?,
                    Page::Save | Page::Load if self.ui.focus < QUICK_SLOT_FOCUS => {
                        self.ui.focus ^= 1
                    }
                    Page::Save | Page::Load => (),
                    Page::Gallery => self.gallery_horizontal(d),
                    Page::Affection => self
                        .ui
                        .input(if d > 0 { Input::Down } else { Input::Up }, count),
                    Page::Chart => self.chart_follow(d > 0),
                    Page::Viewer => self.viewer_move(d, false),
                    Page::Music => self.music_horizontal(d),
                    Page::Reading => {
                        if d < 0 {
                            self.rollback_reading()?;
                        } else {
                            self.reading_next_screen()?;
                        }
                    }
                    _ => {}
                }
            }
            Input::History => {
                if matches!(self.ui.page, Page::Chart | Page::ChartDetail) {
                    self.chart_locate();
                } else if self.ui.page == Page::Viewer {
                    self.activate()?;
                } else if matches!(self.ui.page, Page::Save | Page::Load) {
                    let id = self.selected_slot();
                    if id != 0 && self.slot(id).exists() {
                        self.ask(
                            ConfirmAction::Delete(id),
                            self.tr("刪除存檔 %slot%？", "Delete slot %slot%?")
                                .replace("%slot%", &id.to_string()),
                        );
                    }
                } else if self.ui.page == Page::Reading {
                    self.open_history()?;
                }
            }
            Input::Auto => {
                if self.ui.page == Page::Reading {
                    self.auto = !self.auto;
                    self.skip = false;
                }
            }
            Input::Skip => {
                if self.ui.page == Page::Reading {
                    self.skip = !self.skip;
                    self.auto = false;
                }
            }
            Input::QuickSave => {
                if self.ui.page == Page::Reading {
                    self.save_slot(0)?;
                }
            }
            Input::QuickLoad => {
                if self.slot(0).is_file() {
                    self.ask_load(0);
                } else {
                    self.status = self.tr("尚無快捷存檔", "No quick save").into();
                }
            }
            Input::Confirm => self.activate()?,
        }
        if before == Page::Title && self.ui.page != Page::Title {
            self.media.stop_title_movie();
        }
        if before != self.ui.page
            && matches!(self.ui.page, Page::Save | Page::Load)
            && before != Page::Confirm
        {
            self.slot_cards.get_mut().clear();
        }
        let now = self.media.ticks();
        if before == Page::Reading && self.ui.page != Page::Reading {
            self.paused_at = Some(now);
        }
        if before != Page::Reading && self.ui.page == Page::Reading {
            if let Some(start) = self.paused_at.take() {
                self.next_at = self.next_at.saturating_add(now.wrapping_sub(start));
            }
            self.last_tick = now;
        }
        Ok(())
    }
    fn step_gallery_tab(&mut self, d: i32) {
        self.ui.tab =
            (self.ui.tab as i32 + d).rem_euclid(self.gallery.categories.len() as i32) as usize;
        self.ui.focus = 0;
    }
    fn gallery_flip(&mut self, next: bool) {
        let pages = self
            .gallery
            .category(self.ui.tab)
            .scenes
            .len()
            .div_ceil(GALLERY_PAGE_SIZE);
        if pages > 0 {
            let current = self.ui.focus / GALLERY_PAGE_SIZE;
            let d = if next { 1 } else { -1 };
            self.ui.focus =
                (current as i32 + d).rem_euclid(pages as i32) as usize * GALLERY_PAGE_SIZE;
        }
    }
    fn gallery_horizontal(&mut self, d: i32) {
        match self.ui.focus_zone {
            FocusZone::Pagination { .. } => {
                self.ui.focus_zone = FocusZone::Pagination { next: d > 0 }
            }
            _ => {
                let n = self.gallery.category(self.ui.tab).scenes.len();
                if n > 0 {
                    self.ui.focus = (self.ui.focus as i32 + d).rem_euclid(n as i32) as usize;
                }
            }
        }
    }
    fn gallery_vertical(&mut self, input: Input) {
        let count = self.gallery.category(self.ui.tab).scenes.len();
        let page_start = self.ui.focus / GALLERY_PAGE_SIZE * GALLERY_PAGE_SIZE;
        let end = (page_start + GALLERY_PAGE_SIZE).min(count);
        match (self.ui.focus_zone, input) {
            (FocusZone::Pagination { .. }, Input::Up) if count > 0 => {
                self.ui.focus =
                    (page_start + GALLERY_COLUMNS + self.ui.focus % GALLERY_COLUMNS).min(end - 1);
                self.ui.focus_zone = FocusZone::Content;
            }
            (FocusZone::Content, Input::Up) => self.ui.focus -= GALLERY_COLUMNS,
            (FocusZone::Content, Input::Down) if self.ui.focus + GALLERY_COLUMNS < end => {
                self.ui.focus += GALLERY_COLUMNS
            }
            (FocusZone::Content, Input::Down) if count > GALLERY_PAGE_SIZE => {
                self.ui.focus_zone = FocusZone::Pagination { next: true };
            }
            _ => {}
        }
    }

    pub fn gallery_unlocked(&self, name: &str) -> bool {
        self.vm.get("persistent.unlock_all_routes").truth()
            || self.vm.global.seen_cgs.contains(name)
    }
    pub fn viewer_name(&self) -> Option<&str> {
        self.viewer.as_ref().and_then(|v| self.gallery.current(v))
    }
    fn viewer_move(&mut self, delta: i32, scene_only: bool) {
        let master = self.vm.get("persistent.unlock_all_routes").truth();
        let seen = &self.vm.global.seen_cgs;
        if let Some(viewer) = self.viewer.as_mut() {
            self.gallery.step(viewer, delta, scene_only, |name| {
                master || seen.contains(name)
            });
        }
    }
    fn select_gallery_variant(&mut self, ordinal: usize) {
        let master = self.vm.get("persistent.unlock_all_routes").truth();
        let seen = &self.vm.global.seen_cgs;
        if let Some(viewer) = self.viewer.as_mut() {
            self.gallery
                .select_variant(viewer, ordinal, |name| master || seen.contains(name));
        }
    }
    /// Shared pointer/touch actions; coordinates are in the native 960x544 space.
    pub fn gallery_touch(&mut self, x: i32, y: i32) -> Result<(), String> {
        if self.ui.page == Page::Viewer {
            if let Some(viewer) = self.viewer.as_ref().filter(|v| v.hud_visible) {
                let (_, _, _, count) = self
                    .gallery
                    .viewer_stats(viewer, |name| self.gallery_unlocked(name));
                if let Some(index) = (0..count).find(|i| viewer_variant_rect(*i).contains(x, y)) {
                    self.select_gallery_variant(index);
                    return Ok(());
                }
                if let Some(i) = (0..5).find(|i| viewer_button_rect(*i).contains(x, y)) {
                    return match i {
                        0 => self.input(Input::Left),
                        1 => self.input(Input::Right),
                        2 => self.input(Input::L),
                        3 => self.input(Input::R),
                        _ => self.input(Input::Back),
                    };
                }
            }
            return self.input(Input::Confirm);
        }
        if self.ui.page != Page::Gallery {
            return Ok(());
        }
        if INTERIOR_BACK.contains(x, y) {
            return self.input(Input::Back);
        }
        if let Some(tab) = (0..7).find(|i| gallery_category_rect(*i).contains(x, y)) {
            self.ui.tab = tab;
            self.ui.focus = 0;
            self.ui.focus_zone = FocusZone::Content;
            return Ok(());
        }
        let count = self.gallery.category(self.ui.tab).scenes.len();
        if count == 0 {
            return Ok(());
        }
        let start = self.ui.focus / GALLERY_PAGE_SIZE * GALLERY_PAGE_SIZE;
        for next in [false, true] {
            if gallery_page_rect(next).contains(x, y) {
                self.gallery_flip(next);
                self.ui.focus_zone = FocusZone::Content;
                return Ok(());
            }
        }
        if let Some(index) = (0..GALLERY_PAGE_SIZE)
            .find(|i| gallery_rect(*i).contains(x, y))
            .map(|i| start + i)
            .filter(|i| *i < count)
        {
            self.ui.focus = index;
            self.ui.focus_zone = FocusZone::Content;
            self.activate()?;
        }
        Ok(())
    }
    fn selected_slot(&self) -> usize {
        if self.ui.focus == QUICK_SLOT_FOCUS {
            0
        } else {
            self.ui.slot_page * 4 + self.ui.focus + 1
        }
    }
    fn activate(&mut self) -> Result<(), String> {
        if self.slot_actions_locked(self.media.ticks()) {
            return Ok(());
        }
        let f = self.ui.focus;
        match self.ui.page {
            Page::Title => match f {
                0 => {
                    let latest = (1..=100)
                        .filter_map(|id| {
                            std::fs::metadata(self.slot(id))
                                .ok()
                                .and_then(|m| m.modified().ok())
                                .map(|time| (id, time))
                        })
                        .max_by_key(|(_, time)| *time);
                    if let Some((id, _)) = latest {
                        self.load_slot(id)?
                    } else {
                        self.status = self.tr("尚無原生存檔", "No native save yet").into()
                    }
                }
                1 => self.ask(
                    ConfirmAction::New,
                    self.tr("開始新的物語？", "Start a new story?").into(),
                ),
                2 => self.ui.open(Page::Load),
                3 => self.ui.open(Page::Chart),
                4 => self.ui.open(Page::Gallery),
                5 => self.open_music(),
                6 => self.ui.open(Page::Settings),
                7 => self.ask(ConfirmAction::Quit, self.tr("結束遊戲？", "Quit?").into()),
                _ => {}
            },
            Page::Pause => match f {
                0 => self.ui.back(),
                1 => self.ui.open(Page::Save),
                2 => self.ui.open(Page::Load),
                3 => self.open_history()?,
                4 => self.ui.open(Page::Chart),
                5 => self.ui.open(Page::Affection),
                6 => self.ui.open(Page::Settings),
                7 => self.ask(
                    ConfirmAction::Title,
                    self.tr(
                        "返回標題？未保存進度將丟失。",
                        "Return to title? Unsaved progress will be lost.",
                    )
                    .into(),
                ),
                _ => {}
            },
            Page::Extras => {
                let pages = [
                    Page::Chart,
                    Page::Gallery,
                    Page::Music,
                    Page::Affection,
                    Page::Help,
                    Page::About,
                    Page::Data,
                ];
                if f < pages.len() {
                    if pages[f] == Page::Music {
                        self.open_music();
                    } else {
                        self.ui.open(pages[f]);
                    }
                } else if self.vm.gate("is_tsukishoku_unlocked") {
                    self.begin("eclipse", None)?;
                } else {
                    self.status = self.tr("月蝕尚未解鎖", "Eclipse locked").into()
                }
            }
            Page::Affection => self.affection_activate(),
            Page::Settings => self.setting_adjust(1)?,
            Page::Confirm => {
                if f == 0 {
                    self.confirm()?
                } else {
                    self.ui.back();
                    self.confirm = None;
                }
            }
            Page::Save => {
                let id = self.selected_slot();
                if self.slot(id).exists() {
                    let message = if id == 0 {
                        self.tr("覆蓋快捷存檔？", "Overwrite quick save?").into()
                    } else {
                        self.tr("覆蓋存檔 %slot%？", "Overwrite slot %slot%?")
                            .replace("%slot%", &id.to_string())
                    };
                    self.ask(ConfirmAction::Save(id), message)
                } else {
                    self.save_slot(id)?
                }
            }
            Page::Load => {
                let id = self.selected_slot();
                if self.slot(id).exists() {
                    self.ask_load(id)
                } else {
                    self.status = self.tr("空存檔位", "Empty slot").into()
                }
            }
            Page::Reading => {
                if !self.choices.is_empty() {
                    self.vm.choose(&self.program, f)?;
                    self.advance()?;
                } else {
                    let limit = self.reading_page_limit()?;
                    if self.cursor.as_mut().is_some_and(|c| !c.confirm_to(limit)) {
                        self.next_at =
                            self.media.ticks() + self.preferences.auto_delay as u32 * 1000;
                    } else if !self.reading_next_screen()? {
                        self.advance()?;
                    }
                }
            }
            Page::Chart => {
                if let Some(index) = self.chart_selected() {
                    self.chart_node = Some(index);
                    self.ui.open(Page::ChartDetail);
                    self.status.clear();
                }
            }
            Page::ChartDetail => self.chart_activate_detail()?,
            Page::Gallery => {
                if let FocusZone::Pagination { next } = self.ui.focus_zone {
                    self.gallery_flip(next);
                    return Ok(());
                }
                if let Some(viewer) = self
                    .gallery
                    .open(self.ui.tab, f, |name| self.gallery_unlocked(name))
                {
                    self.viewer_origin = Some(viewer);
                    self.viewer = Some(viewer);
                    self.ui.open(Page::Viewer);
                    self.status.clear();
                } else {
                    self.status = self.tr("尚未閱覽此插畫", "CG not unlocked").into();
                }
            }
            Page::Viewer => {
                if let Some(viewer) = self.viewer.as_mut() {
                    viewer.hud_visible = !viewer.hud_visible;
                }
            }
            Page::Music => match f {
                0..=9 => self.play_track(f)?,
                10 if !self.media.music_active() => self.play_track(self.track)?,
                10 => {
                    self.paused = !self.paused;
                    self.media.audio(if self.paused { 2 } else { 3 }, 0.0)
                }
                11 => self.play_track((self.track + 9) % 10)?,
                12 => self.play_track((self.track + 1) % 10)?,
                13 => {
                    self.media.audio(3, 0.0);
                    self.media.music("", 0)?;
                    self.paused = false;
                }
                _ => {}
            },
            Page::History => {
                if let Some(&(f, _)) = self.history_rows.get(f) {
                    self.vm.state = self.vm.history[f].clone();
                    self.vm.history.truncate(f + 1);
                    self.ui.reset(Page::Reading);
                    self.restore_interaction(None)?;
                    self.restore_audio();
                }
            }
            _ => {}
        }
        Ok(())
    }
    fn play_track(&mut self, index: usize) -> Result<(), String> {
        let result = self
            .audio_path(&self.tracks[index])
            .ok_or_else(|| "Missing music".to_string())
            .and_then(|path| self.media.music(&path, 150));
        match result {
            Ok(()) => {
                self.track = index;
                if self.paused {
                    self.media.audio(3, 0.0);
                }
                self.paused = false;
                self.status.clear();
            }
            Err(error) => {
                self.status = format!("{}: {error}", self.tr("無法播放", "Cannot play track"))
            }
        }
        Ok(())
    }
    pub fn update(&mut self) -> Result<(), String> {
        if self.suspended_at.is_some() {
            return Ok(());
        }
        let now = self.media.ticks();
        let dt = now.wrapping_sub(self.last_tick).min(100) as f64 / 1000.0;
        self.last_tick = now;
        if self.ui.page == Page::Data {
            self.data_tick();
        }
        if self.ui.page == Page::Reading {
            let limit = if self.cursor.is_some() {
                self.reading_page_limit()?
            } else {
                usize::MAX
            };
            if let Some(c) = self.cursor.as_mut() {
                let was_ready = c.ready_at(limit);
                c.tick_to(dt, self.preferences.cps as f64, limit);
                if !was_ready && c.ready_at(limit) {
                    self.next_at = now + self.preferences.auto_delay as u32 * 1000;
                }
            }
            if let Some(Event::Wait(seconds)) = self.wait {
                if seconds.is_some() && now >= self.next_at {
                    self.advance()?;
                }
            } else if self.choices.is_empty() && (self.auto || self.skip) {
                let mut next = self.vm.state.pc;
                while matches!(
                    self.program.ops.get(next).map(|i| &i.op),
                    Some(Op::ClearPage | Op::Label { .. })
                ) {
                    next += 1;
                }
                let read = self.vm.global.read.contains(&next);
                if (self.skip
                    && (self.preferences.skip_unseen || read)
                    && self
                        .cursor
                        .as_ref()
                        .is_none_or(|c| !c.blocked_manually_at(limit)))
                    || (self.auto
                        && now >= self.next_at
                        && self.cursor.as_ref().is_none_or(|c| c.ready_at(limit)))
                {
                    self.activate()?;
                }
            }
        }
        Ok(())
    }
    pub fn poll(&mut self) -> Result<(), String> {
        let (code, x, y) = self
            .media
            .poll_with_title_hover(self.ui.page == Page::Title);
        self.media.check_error()?;
        let held = self.media.slot_direction_held();
        if self.slot_action_context() && self.slot_direction_held && !held {
            self.slot_navigated_at = Some(self.media.ticks());
        }
        self.slot_direction_held = held;
        if code == 0 {
            return Ok(());
        }
        if code == 15 {
            if self.suspended_at.is_none() {
                self.suspended_at = Some(self.media.ticks());
                self.media.stop_title_movie();
                self.media.audio_focus(false);
            }
            return Ok(());
        }
        if code == 16 {
            if let Some(start) = self.suspended_at.take() {
                let now = self.media.ticks();
                if self.ui.page == Page::Reading {
                    self.next_at = self.next_at.saturating_add(now.wrapping_sub(start));
                }
                self.last_tick = now;
                self.media.audio_focus(true);
            }
            return Ok(());
        }
        if self.suspended_at.is_some() {
            return Ok(());
        }
        if code == 20 {
            if self.ui.page == Page::Title {
                if let Some(i) = title_hit(x, y) {
                    self.ui.focus = i;
                }
            }
            return Ok(());
        }
        if code == 19 {
            if self.ui.page == Page::Reading && self.preferences.touch_rollback != 0 {
                return self.input(Input::Rollback);
            }
            return Ok(());
        }
        if code == 14 {
            self.status.clear();
            if crate::fusion_style::interior(self.ui.page) && INTERIOR_BACK.contains(x, y) {
                return self.input(Input::Back);
            }
            if self.ui.page == Page::Data {
                self.ui.focus_zone = FocusZone::Content;
                if DATA_VERIFY.contains(x, y) {
                    return self.input(Input::Confirm);
                }
                if (766..930).contains(&x) && (210..251).contains(&y) {
                    return self.input(if x < 842 { Input::L } else { Input::R });
                }
                return Ok(());
            }
            if self.ui.page == Page::Settings {
                return self.settings_touch(x, y);
            }
            if self.ui.page == Page::Music {
                return self.music_touch(x, y);
            }
            if self.ui.page == Page::Affection {
                return self.affection_touch(x, y);
            }
            if matches!(self.ui.page, Page::Chart | Page::ChartDetail) {
                return self.chart_touch(x, y);
            }
            if matches!(self.ui.page, Page::Gallery | Page::Viewer) {
                return self.gallery_touch(x, y);
            }
            if self.ui.page == Page::Reading && self.choices.is_empty() {
                if self.touch_rollback(x) {
                    return self.input(Input::Rollback);
                }
                self.activate()?;
                return Ok(());
            }
            let count = self.label_count();
            let hit = if self.ui.page == Page::Reading {
                if (150..=810).contains(&x) && y >= 300 {
                    let i = ((y - 300) / 44) as usize;
                    if i < self.choices.len() {
                        Some(i)
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else if matches!(self.ui.page, Page::Save | Page::Load) {
                if quick_slot_rect().contains(x, y) {
                    Some(QUICK_SLOT_FOCUS)
                } else {
                    (0..4).find(|i| save_rect(*i).contains(x, y))
                }
            } else if self.ui.page == Page::Title {
                if (344..616).contains(&x) && (487..515).contains(&y) {
                    self.ui.open(Page::Extras);
                    return Ok(());
                }
                title_hit(x, y)
            } else {
                {
                    let visible = 9;
                    let start = self.ui.focus.saturating_add(1).saturating_sub(visible);
                    (0..count.min(visible))
                        .find(|i| {
                            let r = if self.ui.page == Page::Confirm {
                                confirm_rect(*i)
                            } else {
                                menu_row_rect(self.ui.page, *i)
                            };
                            r.contains(x, y)
                        })
                        .map(|i| start + i)
                }
            };
            if let Some(i) = hit {
                if self.slot_actions_locked(self.media.ticks()) {
                    return Ok(());
                }
                self.ui.focus_zone = FocusZone::Content;
                self.ui.focus = i;
                self.activate()?;
            }
            return Ok(());
        }
        let input = match code {
            1 => Input::Up,
            2 => Input::Down,
            3 => Input::Left,
            4 => Input::Right,
            5 => {
                if self.preferences.circle_confirm {
                    Input::Back
                } else {
                    Input::Confirm
                }
            }
            6 => {
                if self.preferences.circle_confirm {
                    Input::Confirm
                } else {
                    Input::Back
                }
            }
            7 => Input::Start,
            8 => Input::L,
            9 => Input::R,
            10 => Input::Auto,
            11 => Input::Skip,
            12 => Input::History,
            17 => Input::QuickSave,
            18 => Input::QuickLoad,
            _ => Input::Quit,
        };
        self.input(input)
    }
    pub fn reveal_text(&mut self) {
        if let Some(c) = self.cursor.as_mut() {
            c.reveal();
        }
    }
    pub fn checkpoint(&self, name: &str) -> Result<(), String> {
        self.render()?;
        self.media.screenshot(name)?;
        self.media.present();
        self.media.check_error()
    }
    pub fn suspended(&self) -> bool {
        self.suspended_at.is_some()
    }
    pub fn shutdown(&mut self) -> Result<(), String> {
        self.media.stop_title_movie();
        self.persist()
    }
}
pub(super) fn hex_color(s: &str) -> Option<(i32, i32, i32)> {
    let s = s.strip_prefix('#')?;
    if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some((
        i32::from_str_radix(&s[0..2], 16).ok()?,
        i32::from_str_radix(&s[2..4], 16).ok()?,
        i32::from_str_radix(&s[4..6], 16).ok()?,
    ))
}

impl Preferences {
    pub fn validate(&self) -> Result<(), String> {
        if self.touch_rollback > 2
            || self.font > 4
            || !(0..=5).contains(&self.tracking)
            || !(4..=24).contains(&self.line_gap)
            || self.aspect > 2
            || !(18..=34).contains(&self.font_size)
            || !(20..=90).contains(&self.opacity)
            || !(0..=120).contains(&self.cps)
            || !(1..=20).contains(&self.auto_delay)
            || self.volume.iter().any(|v| !(0..=100).contains(v))
        {
            Err("Invalid preferences".into())
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod aspect_default_tests {
    use super::*;

    #[test]
    fn vita_starts_wide_but_desktop_keeps_its_existing_default() {
        assert_eq!(Preferences::defaults_for(true).aspect, 2);
        assert_eq!(Preferences::defaults_for(false).aspect, 0);
    }

    #[test]
    fn saved_aspect_overrides_the_factory_default() {
        for aspect in 0..=2 {
            let saved = Preferences {
                aspect,
                ..Preferences::defaults_for(true)
            };
            let bytes = save::encode_document("preferences-v1", &saved).unwrap();
            let restored: Preferences = save::decode_document("preferences-v1", &bytes).unwrap();
            restored.validate().unwrap();
            assert_eq!(restored.aspect, aspect);
        }
    }
}
