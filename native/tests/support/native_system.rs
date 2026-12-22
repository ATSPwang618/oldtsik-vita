//! Explicit host fake syscalls, exercising real System/InputState/NativeServices.
use blueglass_native::platform::runtime::{ClockReport, RawSample, SystemIo};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    rc::Rc,
};
type Pending = Rc<RefCell<VecDeque<Result<Option<RawSample>, String>>>>;
#[derive(Clone, Default)]
pub struct TestSystem(Pending, Rc<Cell<Option<u32>>>);
impl TestSystem {
    pub fn set_ticks(&self, now: u32) {
        self.1.set(Some(now));
    }
    pub fn push(&self, raw: RawSample) {
        self.0.borrow_mut().push_back(Ok(Some(raw)));
    }
    pub fn fail(&self) {
        self.0
            .borrow_mut()
            .push_back(Err("Synthetic controller read failed".into()));
    }
}
impl SystemIo for TestSystem {
    fn open(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn close(&mut self) {}
    fn sample(&mut self) -> Result<Option<RawSample>, String> {
        self.0.borrow_mut().pop_front().unwrap_or(Ok(None))
    }
    fn ticks(&self) -> u32 {
        self.1.get().unwrap_or(1000)
    }
    fn delay_ms(&mut self, _: u32) -> Result<(), String> {
        Ok(())
    }
    fn clocks(&mut self) -> ClockReport {
        ClockReport {
            rc: [0; 4],
            actual: [444, 222, 222, 111],
        }
    }
}
