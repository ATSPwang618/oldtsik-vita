#![cfg(feature = "native-frontend")]
use blueglass_native::platform::runtime::{ClockReport, InputState, RawSample, System, SystemIo};
use std::{cell::RefCell, collections::VecDeque, rc::Rc};
fn pad(buttons: u32, now_ms: u32) -> RawSample {
    RawSample {
        buttons,
        now_ms,
        ..RawSample::default()
    }
}
#[test]
fn actual_vita_button_priority_matches_existing_action_codes_and_confirm_never_repeats() {
    for (bit, code) in [
        0x10, 0x40, 0x80, 0x20, 0x4000, 0x2000, 8, 0x100, 0x200, 0x8000, 1, 0x1000,
    ]
    .into_iter()
    .zip(1..=12)
    {
        let mut input = InputState::default();
        assert_eq!(input.sample(pad(bit, 10)).unwrap().0, code);
        for now in [10, 100, 359] {
            assert_eq!(input.sample(pad(bit, now)).unwrap().0, 0);
        }
        let expected = if code <= 4 { code } else { 0 };
        assert_eq!(input.sample(pad(bit, 360)).unwrap().0, expected);
        assert_eq!(input.sample(pad(bit, 459)).unwrap().0, 0);
        assert_eq!(input.sample(pad(bit, 460)).unwrap().0, expected);
        input.sample(pad(0, 470)).unwrap();
        assert_eq!(input.sample(pad(bit, 471)).unwrap().0, code);
    }
    assert_eq!(
        InputState::default()
            .sample(pad(0x10 | 0x4000, 0))
            .unwrap()
            .0,
        1
    );
}
#[test]
fn analog_thresholds_and_repeat_deadline_survive_tick_wrap() {
    let mut input = InputState::default();
    assert_eq!(
        input
            .sample(RawSample {
                lx: 63,
                ..pad(0, u32::MAX - 100)
            })
            .unwrap()
            .0,
        3
    );
    assert_eq!(
        input
            .sample(RawSample {
                lx: 63,
                ..pad(0, 248)
            })
            .unwrap()
            .0,
        0
    );
    assert_eq!(
        input
            .sample(RawSample {
                lx: 63,
                ..pad(0, 249)
            })
            .unwrap()
            .0,
        3
    );
    input.sample(pad(0, 250)).unwrap();
    for (lx, ly, code) in [
        (64, 192, 0),
        (192, 64, 0),
        (193, 128, 4),
        (128, 193, 2),
        (128, 63, 1),
    ] {
        input.sample(pad(0, 300)).unwrap();
        assert_eq!(
            input
                .sample(RawSample {
                    lx,
                    ly,
                    ..pad(0, 301)
                })
                .unwrap()
                .0,
            code
        );
    }
}
#[test]
fn touch_release_uses_contact_origin_and_consumes_swipe_and_id_replacement() {
    let mut input = InputState::default();
    let touch = |id, x, y, now| RawSample {
        touch_count: 1,
        touch_id: id,
        touch_x: x,
        touch_y: y,
        ..pad(0, now)
    };
    assert_eq!(input.sample(touch(7, 200, 400, 1)).unwrap().0, 0);
    assert_eq!(input.sample(touch(7, 210, 410, 2)).unwrap().0, 0);
    assert_eq!(input.sample(pad(0, 3)).unwrap(), (14, 100, 200));
    input.sample(touch(8, 200, 400, 4)).unwrap();
    assert_eq!(input.sample(touch(8, 438, 580, 5)).unwrap().0, 0);
    assert_eq!(input.sample(touch(8, 440, 580, 6)).unwrap().0, 19);
    assert_eq!(input.sample(touch(8, 500, 590, 7)).unwrap().0, 0);
    assert_eq!(input.sample(pad(0, 8)).unwrap().0, 0);
    input.sample(touch(8, 200, 400, 9)).unwrap();
    input.sample(touch(9, 300, 400, 10)).unwrap();
    assert_eq!(input.sample(pad(0, 11)).unwrap().0, 0);
}
#[test]
fn lifecycle_preempts_controls_and_quarantines_held_confirm_until_release() {
    let mut input = InputState::default();
    for (lifecycle, code) in [(15, 15), (0, 0), (16, 16), (0, 0)] {
        assert_eq!(
            input
                .sample(RawSample {
                    lifecycle,
                    ..pad(0x4000, 10)
                })
                .unwrap()
                .0,
            code
        );
    }
    input.sample(pad(0, 11)).unwrap();
    assert_eq!(input.sample(pad(0x4000, 12)).unwrap().0, 5);
}
#[derive(Default)]
struct State {
    samples: VecDeque<Result<Option<RawSample>, String>>,
    delays: Vec<u32>,
    clocks: usize,
    opened: usize,
    closed: usize,
    fail_open: bool,
    fail_delay: bool,
}
#[derive(Clone, Default)]
struct Io(Rc<RefCell<State>>);
impl SystemIo for Io {
    fn open(&mut self) -> Result<(), String> {
        let mut s = self.0.borrow_mut();
        if s.fail_open {
            return Err("input init failed".into());
        }
        s.opened += 1;
        Ok(())
    }
    fn close(&mut self) {
        self.0.borrow_mut().closed += 1;
    }
    fn sample(&mut self) -> Result<Option<RawSample>, String> {
        self.0.borrow_mut().samples.pop_front().unwrap_or(Ok(None))
    }
    fn ticks(&self) -> u32 {
        1000
    }
    fn delay_ms(&mut self, ms: u32) -> Result<(), String> {
        let mut s = self.0.borrow_mut();
        if s.fail_delay {
            return Err("sleep failed".into());
        }
        s.delays.push(ms);
        Ok(())
    }
    fn clocks(&mut self) -> ClockReport {
        self.0.borrow_mut().clocks += 1;
        ClockReport {
            rc: [0; 4],
            actual: [444, 222, 222, 111],
        }
    }
}
#[test]
fn real_system_boundary_opens_once_applies_boot_resume_clocks_and_closes_once() {
    let io = Io::default();
    let state = io.0.clone();
    state.borrow_mut().samples.extend([
        Ok(Some(RawSample {
            lifecycle: 15,
            ..pad(0, 10)
        })),
        Ok(Some(RawSample {
            lifecycle: 16,
            ..pad(0, 11)
        })),
    ]);
    {
        let mut system = System::open(io).unwrap();
        assert_eq!(system.poll().unwrap().0, 15);
        assert_eq!(system.poll().unwrap().0, 16);
        system.delay(-1).unwrap();
        system.delay(17).unwrap();
        assert_eq!(system.ticks(), 1000);
    }
    let s = state.borrow();
    assert_eq!((s.opened, s.clocks, s.closed), (1, 2, 1));
    assert_eq!(s.delays, [17]);
}
#[test]
fn no_sample_preserves_held_state_and_io_errors_are_not_reinterpreted_as_release() {
    let io = Io::default();
    let state = io.0.clone();
    state.borrow_mut().samples.extend([
        Ok(Some(pad(0x4000, 10))),
        Ok(None),
        Ok(Some(pad(0x4000, 20))),
        Err("controller read failed".into()),
    ]);
    let mut system = System::open(io).unwrap();
    assert_eq!(system.poll().unwrap().0, 5);
    assert_eq!(system.poll().unwrap().0, 0);
    assert_eq!(system.poll().unwrap().0, 0);
    assert!(system
        .poll()
        .unwrap_err()
        .contains("controller read failed"));
}
#[test]
fn initialization_and_clock_failure_have_distinct_contracts() {
    let io = Io::default();
    io.0.borrow_mut().fail_open = true;
    let state = io.0.clone();
    assert!(System::open(io).is_err());
    assert_eq!(
        state.borrow().closed,
        0,
        "IO init must clean up its own partial acquisition"
    );
    assert!(ClockReport {
        rc: [-1, 0, 0, 0],
        actual: [444, 222, 222, 111]
    }
    .needs_warning());
    assert!(ClockReport {
        rc: [0; 4],
        actual: [333, 222, 222, 111]
    }
    .needs_warning());
    assert!(!ClockReport {
        rc: [0; 4],
        actual: [444, 222, 222, 111]
    }
    .needs_warning());
}
#[test]
fn malformed_raw_contact_or_stick_cannot_activate_ui() {
    for raw in [
        RawSample {
            lx: -1,
            ..Default::default()
        },
        RawSample {
            ly: 256,
            ..Default::default()
        },
        RawSample {
            touch_count: 9,
            ..Default::default()
        },
        RawSample {
            touch_count: 1,
            touch_x: 1920,
            ..Default::default()
        },
        RawSample {
            lifecycle: 13,
            ..Default::default()
        },
    ] {
        assert!(InputState::default().sample(raw).is_err());
    }
}

#[path = "support/native_services.rs"]
mod native_services;

#[test]
fn native_services_adapter_surfaces_poll_and_delay_failures() {
    use blueglass_native::platform::{native::Services, runtime::NativeServices};
    let io = Io::default();
    let state = io.0.clone();
    state.borrow_mut().samples.extend([
        Ok(Some(pad(0x40, 0))),
        Ok(Some(pad(0x40, 20))),
        Err("native touch failure".into()),
    ]);
    let mut service = NativeServices::open(io, native_services::TestServices).unwrap();
    assert_eq!(service.poll(false).0, 2);
    assert_eq!(service.poll(false).0, 0);
    assert_eq!(service.poll(false).0, 0);
    assert!(service
        .check_error()
        .unwrap_err()
        .contains("native touch failure"));
    assert!(service.pace_frame().is_err());
    // A fault is sticky; no later input can activate a new page.
    state
        .borrow_mut()
        .samples
        .push_back(Ok(Some(pad(0x4000, 30))));
    assert_eq!(service.poll(false).0, 0);
    drop(service);
    let io = Io::default();
    let state = io.0.clone();
    let mut service = NativeServices::open(io, native_services::TestServices).unwrap();
    state.borrow_mut().fail_delay = true;
    service.delay(1);
    assert!(service.check_error().is_err());
    // ABI sizes checked here as well as C _Static_asserts.
    assert_eq!(std::mem::size_of::<RawSample>(), 36);
    assert_eq!(std::mem::size_of::<ClockReport>(), 32);
}
