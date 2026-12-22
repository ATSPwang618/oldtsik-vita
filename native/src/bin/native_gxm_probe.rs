//! Isolated hardware probe. Optional read-only asset sample; no game, saves or installation.
#[cfg(all(target_os = "vita", feature = "native-assets"))]
#[path = "../native_assets/probe.rs"]
mod resources;
#[cfg(target_os = "vita")]
fn probe() -> Result<(), String> {
    use blueglass_native::{
        diagnostic_log::{self as log, Level},
        native_gxm::Device,
        render2d::{Blend, Color, Encoder, Filter, Rect},
    };
    let device = Device::open()?;
    #[cfg(feature = "native-assets")]
    let mut assets = resources::Scene::load(&device)?;
    log::write(
        Level::Info,
        format_args!(
            "GXM PROBE native device ready; not the game; no SDL runtime; no clock changes"
        ),
    );
    let mut checker = vec![0u8; 64 * 64 * 4];
    for y in 0..64 {
        for x in 0..64 {
            let c = if (x / 8 + y / 8) % 2 == 0 {
                [221, 234, 255, 255]
            } else {
                [31, 66, 104, 255]
            };
            checker[(y * 64 + x) * 4..(y * 64 + x + 1) * 4].copy_from_slice(&c);
        }
    }
    let image = device.upload_rgba(64, 64, &checker)?;
    let target = device.target(256, 144)?;
    let mut offscreen = Encoder::new(256, 144).map_err(|e| format!("{e:?}"))?;
    offscreen
        .image(
            image.id(),
            image.dimensions(),
            Rect::new(0.0, 0.0, 64.0, 64.0),
            Rect::new(0.0, 0.0, 256.0, 144.0),
            Color::WHITE,
            Blend::Replace,
            Filter::Nearest,
        )
        .map_err(|e| format!("{e:?}"))?;
    offscreen
        .set_clip(Some(Rect::new(32.0, 24.0, 192.0, 96.0)))
        .map_err(|e| format!("{e:?}"))?;
    offscreen
        .rounded(
            Rect::new(16.0, 16.0, 224.0, 112.0),
            18,
            Color::rgba(92, 160, 230, 160),
            Blend::Alpha,
        )
        .map_err(|e| format!("{e:?}"))?;
    device.draw(&offscreen, Some(&target), Color::rgba(11, 25, 48, 255))?;
    #[cfg(not(feature = "native-assets"))]
    let mut frame = Encoder::new(960, 544).map_err(|e| format!("{e:?}"))?;
    for tick in 0..600 {
        if device.buttons() & 0x4000 != 0 {
            break;
        }
        let compose = |frame: &mut Encoder| {
            frame.rounded(
                Rect::new(28.0, 28.0, 904.0, 448.0),
                20,
                Color::rgba(19, 41, 68, 255),
                Blend::Alpha,
            )?;
            frame.image(
                target.id(),
                target.dimensions(),
                Rect::new(0.0, 0.0, 256.0, 144.0),
                Rect::new(48.0, 88.0, 512.0, 288.0),
                Color::WHITE,
                Blend::Alpha,
                Filter::Linear,
            )?;
            let offset = (tick as f32 / 24.0).sin() * 5.0;
            for row in 0..6 {
                let selected = row == (tick / 45) % 6;
                frame.rounded(
                    Rect::new(
                        592.0 + if selected { offset } else { 0.0 },
                        90.0 + row as f32 * 52.0,
                        304.0,
                        40.0,
                    ),
                    9,
                    if selected {
                        Color::rgba(221, 234, 255, 255)
                    } else {
                        Color::rgba(31, 66, 104, 255)
                    },
                    Blend::Alpha,
                )?;
            }
            frame.rounded(
                Rect::new(28.0, 500.0, 904.0, 42.0),
                16,
                Color::rgba(232, 241, 252, 255),
                Blend::Alpha,
            )?;
            Ok::<_, blueglass_native::render2d::Error>(())
        };
        #[cfg(feature = "native-assets")]
        {
            let ready = assets.encode(tick, compose)?;
            device.draw(ready.commands(), None, Color::rgba(11, 25, 48, 255))?;
        }
        #[cfg(not(feature = "native-assets"))]
        {
            frame.clear_commands();
            compose(&mut frame).map_err(|e| format!("{e:?}"))?;
            device.draw(&frame, None, Color::rgba(11, 25, 48, 255))?;
        }
        device.present()?;
    }
    log::write(
        Level::Info,
        format_args!(
            "GXM PROBE finished; correctness/render output still requires on-device inspection"
        ),
    );
    Ok(())
}
fn main() {
    #[cfg(target_os = "vita")]
    {
        use blueglass_native::diagnostic_log::{self as log, Level};
        log::start();
        let result = probe();
        if let Err(e) = &result {
            log::write(Level::Error, format_args!("GXM PROBE failed: {e}"));
        }
        log::stop();
        if result.is_err() {
            std::process::exit(1);
        }
    }
    #[cfg(not(target_os = "vita"))]
    eprintln!("native-gxm-probe is a Vita hardware probe; host render2d tests do not initialize graphics.");
}
