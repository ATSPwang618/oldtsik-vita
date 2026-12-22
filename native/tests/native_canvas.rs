#![cfg(feature = "native-assets")]
use blueglass_native::{
    native_assets::{SceneDevice, UiCanvas},
    render2d::{Color, Encoder, TextureId},
    ui_motion::{Frame, Style},
};
use std::{cell::RefCell, rc::Rc};
type BatchRecord = (u32, Vec<[f32; 4]>, Vec<u8>);
type DrawRecord = (u32, Vec<BatchRecord>);
#[derive(Default)]
struct State {
    next: u32,
    draws: Vec<DrawRecord>,
    fail: bool,
}
#[derive(Clone, Default)]
struct Device(Rc<RefCell<State>>);
impl SceneDevice for Device {
    type Target = TextureId;
    fn target(&self) -> Result<TextureId, String> {
        let mut s = self.0.borrow_mut();
        s.next += 1;
        Ok(TextureId(s.next))
    }
    fn id(t: &TextureId) -> TextureId {
        *t
    }
    fn draw(&self, e: &Encoder, target: Option<&TextureId>, _: Color) -> Result<(), String> {
        let mut s = self.0.borrow_mut();
        if s.fail {
            return Err("draw failed".into());
        }
        let mut batches = Vec::new();
        for b in e.batches() {
            let mut rects = Vec::new();
            let mut alpha = Vec::new();
            for q in b.first_quad..b.first_quad + b.quads {
                let v = &e.vertices()[q as usize * 4..q as usize * 4 + 4];
                rects.push([v[0].x, v[0].y, v[3].x - v[0].x, v[3].y - v[0].y]);
                alpha.push(v[0].color[3]);
            }
            batches.push((b.texture.0, rects, alpha));
        }
        s.draws.push((target.map_or(0, |t| t.0), batches));
        Ok(())
    }
}
fn scene() -> Encoder {
    let mut e = Encoder::new(960, 544).unwrap();
    e.fill(
        blueglass_native::render2d::Rect::new(10.0, 20.0, 5.0, 6.0),
        Color::WHITE,
        blueglass_native::render2d::Blend::Alpha,
    )
    .unwrap();
    e
}
fn frame(alpha: i32, offset: i32, style: Style) -> Frame {
    Frame {
        changed: true,
        alpha,
        offset,
        style,
    }
}
#[test]
fn canvas_history_swap_and_modal_backdrop_preserve_the_outgoing_pixels() {
    let d = Device::default();
    let state = d.0.clone();
    let mut ui = UiCanvas::new(d);
    assert!(ui.end(frame(255, 0, Style::Dissolve), None).is_err());
    ui.capture(false, false, &scene()).unwrap();
    ui.end(frame(255, 0, Style::Dissolve), None).unwrap();
    assert_eq!(state.borrow().next, 3);
    state.borrow_mut().draws.clear();
    ui.capture(true, true, &scene()).unwrap();
    ui.end(frame(0, 0, Style::Dialog), None).unwrap();
    let s = state.borrow();
    let captured = &s.draws[0];
    assert_eq!(captured.1[0].0, 1);
    assert_eq!(captured.1[1].0, 0);
    assert_eq!(captured.1[1].2[0], 165);
    let history = s.draws.iter().find(|d| d.0 == 3).unwrap();
    assert_eq!(history.1[0].0, 1);
    drop(s);
    state.borrow_mut().fail = true;
    assert!(ui.capture(false, false, &scene()).is_err());
    state.borrow_mut().fail = false;
    assert!(ui.end(frame(128, 0, Style::Dialog), None).is_err());
    ui.release();
    assert!(!ui.valid());
}
#[test]
fn content_motion_uses_new_header_and_footer_and_only_slides_the_body_band() {
    let d = Device::default();
    let state = d.0.clone();
    let mut ui = UiCanvas::new(d);
    ui.capture(false, false, &scene()).unwrap();
    ui.end(frame(255, 0, Style::Dissolve), None).unwrap();
    ui.capture(true, false, &scene()).unwrap();
    state.borrow_mut().draws.clear();
    ui.end(frame(128, 10, Style::Content), None).unwrap();
    let s = state.borrow();
    let history = &s.draws[0];
    assert_ne!(history.0, 0);
    assert_eq!(history.1[0].1[0], [0.0, 0.0, 960.0, 544.0]);
    assert_eq!(history.1[1].1[0], [0.0, 80.0, 960.0, 416.0]);
    assert_eq!(history.1[2].1[0], [10.0, 80.0, 950.0, 416.0]);
    assert_eq!(history.1[2].2, [128]);
    assert_eq!(s.draws.last().unwrap().0, 0);
}
#[test]
fn failed_gallery_composition_requires_artwork_instead_of_silent_fallback() {
    let d = Device::default();
    let mut ui = UiCanvas::new(d);
    ui.capture(false, false, &scene()).unwrap();
    ui.end(frame(255, 0, Style::Dissolve), None).unwrap();
    ui.capture(true, false, &scene()).unwrap();
    assert!(ui.end(frame(100, 0, Style::GalleryOpen), None).is_err());
    assert!(ui.end(frame(256, 0, Style::Dissolve), None).is_err());
}
