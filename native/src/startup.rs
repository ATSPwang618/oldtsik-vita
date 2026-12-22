//! First-run recovery screen. It neither loads the game assets nor opens saves.
use crate::{app::App, platform::Media, ui::Rect};
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct Report {
    pub details: Vec<String>,
}

#[cfg(feature = "media")]
pub fn open(root: PathBuf, saves: PathBuf) -> Result<App, Report> {
    open_with_title_music(root, saves, true)
}

#[cfg(any(feature = "media", all(target_os = "vita", feature = "native-video")))]
pub fn open_with_title_music(
    root: PathBuf,
    saves: PathBuf,
    title_music: bool,
) -> Result<App, Report> {
    #[cfg(feature = "media")]
    let factory_root = root.clone();
    #[cfg(all(target_os = "vita", feature = "native-video"))]
    let factory_saves = saves.clone();
    open_with_media(root, saves, title_music, move |data| {
        #[cfg(feature = "media")]
        {
            Media::with_data(factory_root.to_str().ok_or("Non UTF8 root")?, data)
        }
        #[cfg(all(target_os = "vita", feature = "native-video"))]
        {
            let multimedia = crate::native_audio::NativeMultimedia::open_vita(
                data.clone(),
                crate::native_video::FallbackTitleVideo::vita(),
            )?;
            Media::open_vita(
                data.clone(),
                Some(Path::new("app0:")),
                Some(&factory_saves),
                multimedia,
            )
        }
    })
}
pub fn open_with_media(
    root: PathBuf,
    saves: PathBuf,
    title_music: bool,
    factory: impl FnOnce(&crate::pak::Data) -> Result<Media, String>,
) -> Result<App, Report> {
    const MASK: &str = "gui/transitions/bands-v1.bin";
    let data = crate::pak::Data::open(&root).map_err(|e| Report {
        details: vec![format!("{}: {e}", crate::pak::NAME)],
    })?;
    let mut details = Vec::new();
    for name in [
        "story.json",
        "assets.json",
        "gui/title.png",
        "gui/menu.png",
        MASK,
    ] {
        match data.len(name) {
            Ok(n) if n != 0 => (),
            Ok(_) => details.push(format!("Invalid file: {name}")),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                details.push(format!("Missing: {name}"))
            }
            Err(err) => details.push(format!("Cannot access {name}: {err}")),
        }
    }
    if !details.is_empty() {
        return Err(Report { details });
    }
    let valid_mask = data
        .read(MASK, 9848)
        .is_ok_and(|bytes| bytes.len() == 9848 && bytes.starts_with(b"BGMSK01\0"));
    if !valid_mask {
        return Err(Report {
            details: vec![format!("Invalid transition mask: {MASK}")],
        });
    }
    App::open_with_media(root, saves, title_music, factory).map_err(|error| Report {
        details: vec![error],
    })
}

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Retry,
    Exit,
}
const RETRY: Rect = Rect {
    x: 56,
    y: 434,
    w: 260,
    h: 56,
};
const EXIT: Rect = Rect {
    x: 336,
    y: 434,
    w: 248,
    h: 56,
};

pub fn action(code: i32, x: i32, y: i32) -> Action {
    match code {
        5 => Action::Retry,
        6 | 13 => Action::Exit,
        14 if RETRY.contains(x, y) => Action::Retry,
        14 if EXIT.contains(x, y) => Action::Exit,
        _ => Action::None,
    }
}

pub struct DiagnosticMedia(Media);
impl DiagnosticMedia {
    pub fn with_media(media: Media) -> Self {
        Self(media)
    }
    pub fn render_once(&self, report: &Report, root: &Path) -> Result<(), String> {
        self.render(report, root);
        self.0.present();
        self.0.check_error()
    }

    #[cfg(any(feature = "media", all(target_os = "vita", feature = "native-video")))]
    pub fn new() -> Result<Self, String> {
        Media::diagnostic().map(Self)
    }
    pub fn wait(&self, report: &Report, root: &Path) -> Action {
        loop {
            if let Err(error) = self.render_once(report, root) {
                crate::diagnostic_log::write(
                    crate::diagnostic_log::Level::Error,
                    format_args!("DATA recovery render failed: {error}"),
                );
                return Action::Exit;
            }
            let (code, x, y) = self.0.poll();
            if let Err(error) = self.0.check_error() {
                crate::diagnostic_log::write(
                    crate::diagnostic_log::Level::Error,
                    format_args!("DATA recovery screen failed: {error}"),
                );
                return Action::Exit;
            }
            let next = action(code, x, y);
            if next != Action::None {
                return next;
            }
            self.0.delay(20);
        }
    }
    pub fn render(&self, report: &Report, root: &Path) {
        let m = &self.0;
        m.clear((6, 18, 47));
        m.rect(0, 110, 960, 290, (11, 28, 66, 255));
        self.print(56, 32, 2, "BLUEGLASS NATIVE / DATA SETUP", (140, 179, 221));
        self.print(56, 72, 4, "GAME DATA NOT READY", (227, 242, 255));
        m.line(56, 117, 848, (130, 176, 217, 140));
        self.print(
            56,
            138,
            2,
            "COPY TSUKIHIME-CLASSIC.PAK TO:",
            (175, 203, 234),
        );
        let path = root.to_string_lossy();
        for (i, line) in wrap_ascii(&path, 68).take(2).enumerate() {
            self.print(56, 163 + i as i32 * 18, 2, &line, (227, 242, 255));
        }
        self.print(
            56,
            210,
            2,
            "CHECK THE FOLLOWING BEFORE RETRYING:",
            (175, 203, 234),
        );
        for (i, line) in report
            .details
            .iter()
            .flat_map(|s| wrap_ascii(s, 68))
            .take(7)
            .enumerate()
        {
            self.print(56, 237 + 20 * i as i32, 2, &line, (227, 242, 255));
        }
        m.rect(RETRY.x, RETRY.y, RETRY.w, RETRY.h, (34, 64, 113, 255));
        m.rect(EXIT.x, EXIT.y, EXIT.w, EXIT.h, (26, 45, 79, 255));
        self.print(75, 456, 2, "CROSS / ENTER: RETRY", (227, 242, 255));
        self.print(354, 456, 2, "CIRCLE / ESC: EXIT", (227, 242, 255));
        self.print(
            56,
            511,
            2,
            "SAVES ARE NOT RESET BY THIS SCREEN.",
            (148, 189, 223),
        );
    }
    fn print(&self, x: i32, y: i32, scale: i32, text: &str, color: (i32, i32, i32)) {
        for (i, ch) in text.chars().take((848 / (6 * scale)) as usize).enumerate() {
            for (row, bits) in glyph(ch).into_iter().enumerate() {
                for col in 0..5 {
                    if bits & (16 >> col) != 0 {
                        self.0.rect(
                            x + (i as i32 * 6 + col) * scale,
                            y + row as i32 * scale,
                            scale,
                            scale,
                            (color.0, color.1, color.2, 255),
                        );
                    }
                }
            }
        }
    }
    #[cfg(feature = "test-input")]
    pub fn inject_confirm(&self) {
        self.0.inject_event(0, 5, false);
    }
    #[cfg(feature = "test-input")]
    pub fn screenshot(&self, path: &str) -> Result<(), String> {
        self.0.screenshot(path)
    }
    #[cfg(feature = "test-input")]
    pub fn lit_pixels(&self, x: i32, y: i32, w: i32, h: i32) -> Result<usize, String> {
        let mut visible = 0;
        for col in (x..x + w).step_by(2) {
            for row in (y..y + h).step_by(2) {
                if self.0.test_output_rgb(col, row)?[0] > 100 {
                    visible += 4;
                }
            }
        }
        Ok(visible)
    }
}

fn wrap_ascii(text: &str, width: usize) -> impl Iterator<Item = String> {
    let chars: Vec<char> = text
        .chars()
        .map(|ch| {
            if ch.is_ascii_graphic() || ch == ' ' {
                ch
            } else {
                '?'
            }
        })
        .take(width * 7)
        .collect();
    chars
        .chunks(width)
        .map(|s| s.iter().collect())
        .collect::<Vec<_>>()
        .into_iter()
}

// Original small 5x7 emergency glyphs, intentionally independent of external TTF fonts.
fn glyph(ch: char) -> [u8; 7] {
    match ch {
        'a' => [0, 0, 14, 1, 15, 17, 15],
        'b' => [16, 16, 30, 17, 17, 17, 30],
        'c' => [0, 0, 15, 16, 16, 16, 15],
        'd' => [1, 1, 15, 17, 17, 17, 15],
        'e' => [0, 0, 14, 17, 31, 16, 14],
        'f' => [6, 8, 30, 8, 8, 8, 8],
        'g' => [0, 0, 15, 17, 15, 1, 14],
        'h' => [16, 16, 30, 17, 17, 17, 17],
        'i' => [4, 0, 12, 4, 4, 4, 14],
        'j' => [2, 0, 6, 2, 2, 18, 12],
        'k' => [16, 16, 18, 20, 24, 20, 18],
        'l' => [12, 4, 4, 4, 4, 4, 14],
        'm' => [0, 0, 26, 21, 21, 21, 21],
        'n' => [0, 0, 30, 17, 17, 17, 17],
        'o' => [0, 0, 14, 17, 17, 17, 14],
        'p' => [0, 0, 30, 17, 30, 16, 16],
        'q' => [0, 0, 15, 17, 15, 1, 1],
        'r' => [0, 0, 22, 25, 16, 16, 16],
        's' => [0, 0, 15, 16, 14, 1, 30],
        't' => [8, 8, 30, 8, 8, 9, 6],
        'u' => [0, 0, 17, 17, 17, 19, 13],
        'v' => [0, 0, 17, 17, 17, 10, 4],
        'w' => [0, 0, 17, 17, 21, 21, 10],
        'x' => [0, 0, 17, 10, 4, 10, 17],
        'y' => [0, 0, 17, 17, 15, 1, 14],
        'z' => [0, 0, 31, 2, 4, 8, 31],
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' => [14, 17, 16, 16, 16, 17, 14],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [14, 17, 16, 23, 17, 17, 14],
        'H' => [17, 17, 17, 31, 17, 17, 17],
        'I' => [14, 4, 4, 4, 4, 4, 14],
        'J' => [7, 2, 2, 2, 2, 18, 12],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' => [17, 25, 21, 19, 17, 17, 17],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'Q' => [14, 17, 17, 17, 21, 18, 13],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        'W' => [17, 17, 17, 21, 21, 27, 17],
        'X' => [17, 17, 10, 4, 10, 17, 17],
        'Y' => [17, 17, 10, 4, 4, 4, 4],
        'Z' => [31, 1, 2, 4, 8, 16, 31],
        '0' => [14, 17, 19, 21, 25, 17, 14],
        '1' => [4, 12, 4, 4, 4, 4, 14],
        '2' => [14, 17, 1, 2, 4, 8, 31],
        '3' => [30, 1, 1, 14, 1, 1, 30],
        '4' => [2, 6, 10, 18, 31, 2, 2],
        '5' => [31, 16, 16, 30, 1, 1, 30],
        '6' => [14, 16, 16, 30, 17, 17, 14],
        '7' => [31, 1, 2, 4, 8, 8, 8],
        '8' => [14, 17, 17, 14, 17, 17, 14],
        '9' => [14, 17, 17, 15, 1, 1, 14],
        '-' => [0, 0, 0, 31, 0, 0, 0],
        '_' => [0, 0, 0, 0, 0, 0, 31],
        '/' => [1, 1, 2, 4, 8, 16, 16],
        '\\' => [16, 16, 8, 4, 2, 1, 1],
        ':' => [0, 4, 4, 0, 4, 4, 0],
        '.' => [0, 0, 0, 0, 0, 0, 4],
        ' ' => [0; 7],
        _ => [14, 17, 1, 2, 4, 0, 4],
    }
}
