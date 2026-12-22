#![cfg(feature = "native-assets")]
use blueglass_native::{
    native_assets::{SceneDevice, SceneSlot, Scenes},
    render2d::{Color, Encoder, TextureId},
};
use std::{cell::RefCell, rc::Rc};
#[derive(Default)]
struct State {
    next: u32,
    draws: usize,
    fail: bool,
    screen: Vec<(u32, Vec<[f32; 4]>, Vec<u8>)>,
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
        s.draws += 1;
        if target.is_none() {
            for b in e.batches() {
                let mut rects = Vec::new();
                let mut alphas = Vec::new();
                for q in b.first_quad..b.first_quad + b.quads {
                    let v = &e.vertices()[q as usize * 4..q as usize * 4 + 4];
                    rects.push([v[0].x, v[0].y, v[3].x - v[0].x, v[3].y - v[0].y]);
                    alphas.push(v[0].color[3]);
                }
                s.screen.push((b.texture.0, rects, alphas));
            }
        }
        Ok(())
    }
}
fn scene() -> Encoder {
    Encoder::new(960, 544).unwrap()
}
#[test]
fn scene_targets_are_lazy_and_invalid_capture_cannot_publish_stale_output() {
    let d = Device::default();
    let state = d.0.clone();
    let mut scenes = Scenes::new(d);
    assert_eq!(state.borrow().next, 0);
    assert!(scenes.dissolve(0.5).is_err());
    scenes
        .capture(SceneSlot::Old, &scene(), Color::WHITE)
        .unwrap();
    assert_eq!(state.borrow().next, 1);
    assert!(scenes.dissolve(0.5).is_err());
    scenes
        .capture(SceneSlot::New, &scene(), Color::WHITE)
        .unwrap();
    scenes.dissolve(0.5).unwrap();
    let s = state.borrow();
    assert_eq!(s.screen[0].0, 1);
    assert_eq!(s.screen[1].0, 2);
    assert_eq!(s.screen[1].2, [127]);
    drop(s);
    state.borrow_mut().fail = true;
    assert!(scenes
        .capture(SceneSlot::New, &scene(), Color::WHITE)
        .is_err());
    state.borrow_mut().fail = false;
    assert!(scenes.dissolve(1.0).is_err());
    scenes
        .capture(SceneSlot::New, &scene(), Color::WHITE)
        .unwrap();
    assert!(scenes.dissolve(f64::NAN).is_err());
    scenes.dissolve(1.0).unwrap();
    assert_eq!(state.borrow().next, 2);
    scenes.release();
    assert!(scenes.dissolve(1.0).is_err());
}
#[test]
fn mask_groups_equal_alpha_and_preserves_four_by_three_border() {
    let d = Device::default();
    let state = d.0.clone();
    let mut scenes = Scenes::new(d);
    for slot in [SceneSlot::Old, SceneSlot::New] {
        scenes.capture(slot, &scene(), Color::WHITE).unwrap();
    }
    let mut coverage = [0u8; 960];
    coverage[120..300].fill(128);
    coverage[300..840].fill(255);
    scenes.mask(true, Some(64), &coverage).unwrap();
    let s = state.borrow();
    assert_eq!(s.screen.len(), 2);
    assert_eq!(s.screen[0].0, 1);
    assert_eq!(s.screen[1].0, 2);
    assert_eq!(s.screen[1].1.len(), 6);
    assert_eq!(s.screen[1].1[4], [120.0, 2.0, 180.0, 540.0]);
    assert_eq!(s.screen[1].2, [64, 64, 64, 64, 128, 255]);
}
#[test]
fn scroll_clips_playfield_and_uses_master_extent_not_pillars_as_source() {
    let d = Device::default();
    let state = d.0.clone();
    let mut scenes = Scenes::new(d);
    for slot in [SceneSlot::Old, SceneSlot::New] {
        scenes.capture(slot, &scene(), Color::WHITE).unwrap();
    }
    scenes.scroll((-480, 0), Some(100), (false, false)).unwrap();
    let s = state.borrow();
    let last = s.screen.last().unwrap();
    assert_eq!(last.0, 2);
    assert_eq!(last.1, [[600.0, 2.0, 240.0, 540.0]]);
    drop(s);
    let before = state.borrow().draws;
    assert!(scenes.scroll((i32::MIN, 0), None, (true, true)).is_err());
    assert_eq!(state.borrow().draws, before);
}

#[test]
fn shake_only_requires_the_captured_incoming_scene() {
    let d = Device::default();
    let state = d.0.clone();
    let mut scenes = Scenes::new(d);
    scenes
        .capture(SceneSlot::New, &scene(), Color::WHITE)
        .unwrap();
    scenes.shake(4, -3).unwrap();
    assert_eq!(state.borrow().screen[0].1, [[4.0, 0.0, 956.0, 541.0]]);
}
