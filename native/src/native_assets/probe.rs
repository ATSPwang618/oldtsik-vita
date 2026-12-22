//! Read-only native-resource sample, deliberately not an alternative game UI.
use blueglass_native::{
    diagnostic_log::{self as log, Level},
    native_assets::{Fonts, GxmUpload, ImageCache, Painter, ReadyPaintFrame, TextCache},
    native_gxm::Device,
    pak::Data,
    render2d::Encoder,
    ui::Rect,
};
pub struct Scene {
    painter: Painter<GxmUpload, GxmUpload>,
    title_face: u8,
    body_face: u8,
}
impl Scene {
    pub fn load(device: &Device) -> Result<Self, String> {
        let root = std::env::args()
            .nth(1)
            .unwrap_or_else(|| "ux0:data/Tsukihime-classic".into());
        let data = Data::open(std::path::Path::new(&root))
            .map_err(|e| format!("Asset probe data: {e}"))?;
        let mut fonts = Fonts::new(data.clone());
        let title_face = fonts.ui_face(7);
        let body_face = fonts.ui_face(0);
        // Do not quietly label the geometry-only fallback an asset success.
        if !fonts.has_face(title_face) || !fonts.has_face(body_face) {
            return Err("Asset probe requires player-provided/bundled title and body fonts".into());
        }
        let cache = TextCache::new(GxmUpload(device.clone()), 512, 4)?;
        let images = ImageCache::new(data, GxmUpload(device.clone()), 24 * 1024 * 1024)?;
        let painter = Painter::new(fonts, cache, images);
        log::write(Level::Info, format_args!("GXM ASSETS ready: read-only data; title_face={title_face} body_face={body_face}; no save access"));
        Ok(Self {
            painter,
            title_face,
            body_face,
        })
    }
    pub fn encode<'c>(
        &'c mut self,
        tick: u32,
        geometry: impl Fn(&mut Encoder) -> Result<(), blueglass_native::render2d::Error>,
    ) -> Result<ReadyPaintFrame<'c, GxmUpload, GxmUpload>, String> {
        let Self {
            painter,
            title_face,
            body_face,
        } = self;
        let ready = painter.encode_frame(960, 544, |paint| {
            paint.ui().geometry(|commands| geometry(commands))?;
            paint.image(
                "gui/title.png",
                Rect {
                    x: 48,
                    y: 88,
                    w: 512,
                    h: 288,
                },
                255,
                0,
            )?;
            let ui = paint.ui();
            // Exercise the real title silhouette, regular UI baseline, and raw
            // story-glyph interfaces rather than hand-encoding a second UI style.
            ui.title_highlight("月姬 · 原生资源验证", 48, 32, 28, *title_face as i32)?;
            for (row, caption) in [
                "物语开始",
                "物语继续",
                "绘画鉴赏",
                "音乐鉴赏",
                "选项设置",
                "关于项目",
            ]
            .iter()
            .enumerate()
            {
                let selected = row as u32 == (tick / 45) % 6;
                let x = 612
                    + if selected {
                        ((tick as f32 / 24.0).sin() * 5.0) as i32
                    } else {
                        0
                    };
                ui.baseline_text(
                    caption,
                    (x, 118 + row as i32 * 52),
                    (24, *body_face as i32),
                    if selected {
                        (20, 39, 65)
                    } else {
                        (255, 255, 255)
                    },
                )?;
            }
            for (row, alpha) in [128, 255].iter().enumerate() {
                let mut x = 48;
                for ch in "月光静静地落在窗边。".chars() {
                    let mut bytes = [0u8; 4];
                    ui.story_glyph(
                        ch.encode_utf8(&mut bytes),
                        (x, 420 + row as i32 * 36),
                        (24, *body_face as i32),
                        (235, 241, 252),
                        0,
                        *alpha,
                    )?;
                    x += ui.story_width(ch, 24, *body_face as i32)? + 1;
                }
            }
            Ok(())
        })?;
        if tick == 1 || tick == 599 {
            log::write(
                Level::Info,
                format_args!(
                    "GXM PAINT frame={tick} text={:?} images={:?}",
                    ready.text(),
                    ready.images()
                ),
            );
        }
        Ok(ready)
    }
}
