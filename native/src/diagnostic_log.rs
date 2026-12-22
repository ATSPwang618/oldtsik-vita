//! Best-effort, bounded console output. No sockets, files or per-frame records.
use std::{
    collections::VecDeque,
    fmt::{self, Write},
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering},
        Arc, Mutex, OnceLock,
    },
    thread,
    time::{Duration, Instant},
};

#[cfg(target_os = "vita")]
extern "C" {
    fn sceKernelGetThreadId() -> i32;
    fn sceKernelWaitThreadEnd(id: i32, status: *mut i32, timeout: *mut u32) -> i32;
}
pub const MAX_LINE_BYTES: usize = 896;
pub const QUEUE_CAPACITY: usize = 128;
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Error,
    Warn,
    Info,
    Debug,
}
impl Level {
    fn name(self) -> &'static str {
        match self {
            Self::Error => "ERROR",
            Self::Warn => "WARN",
            Self::Info => "INFO",
            Self::Debug => "DEBUG",
        }
    }
}
struct Line {
    bytes: [u8; MAX_LINE_BYTES + 1],
    len: usize,
    truncated: bool,
}
impl Line {
    fn new() -> Self {
        Self {
            bytes: [0; MAX_LINE_BYTES + 1],
            len: 0,
            truncated: false,
        }
    }
    fn finish(mut self) -> Self {
        if self.truncated {
            let tail = b" [truncated]";
            self.bytes[self.len..self.len + tail.len()].copy_from_slice(tail);
            self.len += tail.len();
        }
        self.bytes[self.len] = b'\n';
        self.len += 1;
        self
    }
    fn text(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.len]).expect("logger preserves UTF-8")
    }
}
impl Write for Line {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        if self.truncated {
            return Ok(());
        }
        for ch in s.chars() {
            let ch = if ch.is_control() { ' ' } else { ch };
            if self.len + ch.len_utf8() > MAX_LINE_BYTES - 14 {
                self.truncated = true;
                break;
            }
            let mut buf = [0; 4];
            let b = ch.encode_utf8(&mut buf).as_bytes();
            self.bytes[self.len..self.len + b.len()].copy_from_slice(b);
            self.len += b.len();
        }
        Ok(())
    }
}
struct State {
    queue: Mutex<VecDeque<Line>>,
    stopping: AtomicBool,
    done: AtomicBool,
    joined: AtomicBool,
    join_ok: AtomicBool,
    #[cfg(target_os = "vita")]
    thread_id: std::sync::atomic::AtomicI32,
    accepted: AtomicU32,
    completed: AtomicU32,
    dropped: AtomicU32,
    failures: AtomicU32,
}
#[derive(Debug)]
pub struct Stats {
    pub accepted: u32,
    pub completed: u32,
    pub dropped: u32,
    pub write_failures: u32,
}
pub struct Console {
    state: Arc<State>,
    origin: Instant,
    worker: Mutex<Option<thread::JoinHandle<()>>>,
}
impl Console {
    pub fn start(sink: impl Fn(&str) -> i32 + Send + 'static) -> std::io::Result<Self> {
        let state = Arc::new(State {
            queue: Mutex::new(VecDeque::with_capacity(QUEUE_CAPACITY)),
            stopping: AtomicBool::new(false),
            done: AtomicBool::new(false),
            joined: AtomicBool::new(false),
            join_ok: AtomicBool::new(false),
            #[cfg(target_os = "vita")]
            thread_id: std::sync::atomic::AtomicI32::new(0),
            accepted: AtomicU32::new(0),
            completed: AtomicU32::new(0),
            dropped: AtomicU32::new(0),
            failures: AtomicU32::new(0),
        });
        let worker = state.clone();
        let handle = thread::Builder::new()
            .name("bg-console".into())
            .stack_size(64 * 1024)
            .spawn(move || {
                #[cfg(target_os = "vita")]
                worker
                    .thread_id
                    .store(unsafe { sceKernelGetThreadId() }, Ordering::Release);
                loop {
                    let line = {
                        let mut q = worker.queue.lock().unwrap_or_else(|e| e.into_inner());
                        match q.pop_front() {
                            Some(line) => Some(line),
                            None if worker.stopping.load(Ordering::Acquire) => break,
                            None => None,
                        }
                    };
                    if let Some(line) = line {
                        // A faulty host test sink must not make stop wait indefinitely.
                        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            sink(line.text())
                        }));
                        if !matches!(result, Ok(n) if n >= 0) {
                            worker.failures.fetch_add(1, Ordering::Relaxed);
                        }
                        worker.completed.fetch_add(1, Ordering::Relaxed);
                    } else {
                        thread::sleep(Duration::from_millis(8));
                    }
                }
                worker.done.store(true, Ordering::Release);
            })?;
        Ok(Self {
            state,
            origin: Instant::now(),
            worker: Mutex::new(Some(handle)),
        })
    }
    pub fn write(&self, level: Level, args: fmt::Arguments<'_>) -> bool {
        if level == Level::Debug {
            return false;
        }
        let mut line = Line::new();
        let _ = write!(
            line,
            "[TSUKIHIME-2000] {} {} {}",
            self.origin.elapsed().as_millis(),
            level.name(),
            args
        );
        if let Ok(mut queue) = self.state.queue.try_lock() {
            if !self.state.stopping.load(Ordering::Acquire) && queue.len() < QUEUE_CAPACITY {
                queue.push_back(line.finish());
                self.state.accepted.fetch_add(1, Ordering::Relaxed);
                return true;
            }
        }
        self.state.dropped.fetch_add(1, Ordering::Relaxed);
        false
    }
    pub fn stats(&self) -> Stats {
        let s = &self.state;
        Stats {
            accepted: s.accepted.load(Ordering::Relaxed),
            completed: s.completed.load(Ordering::Relaxed),
            dropped: s.dropped.load(Ordering::Relaxed),
            write_failures: s.failures.load(Ordering::Relaxed),
        }
    }
    /// Bound the sink-drain wait. On Vita, also bound kernel-thread termination.
    /// Host std join may exceed the budget during platform TLS teardown; in that
    /// case return false (do not report a within-budget shutdown).
    /// On Vita, wait for the kernel
    /// thread to end as well: Rust's finished flag precedes pthread TLS cleanup.
    /// If unfinished, retain the JoinHandle for a later stop; never detach/cancel.
    pub fn stop(&self, budget: Duration) -> bool {
        self.state.stopping.store(true, Ordering::Release);
        let start = Instant::now();
        loop {
            if self.state.joined.load(Ordering::Acquire) {
                return self.state.join_ok.load(Ordering::Acquire);
            }
            let remaining = budget.saturating_sub(start.elapsed());
            if remaining.is_zero() {
                return false;
            }
            if let Ok(mut worker) = self.worker.try_lock() {
                let finished = worker
                    .as_ref()
                    .is_some_and(|handle| self.worker_finished(handle, remaining));
                if finished {
                    let ok = worker.take().unwrap().join().is_ok();
                    self.state.join_ok.store(ok, Ordering::Release);
                    self.state.joined.store(true, Ordering::Release);
                    return ok && start.elapsed() <= budget;
                }
            }
            thread::sleep(Duration::from_millis(1));
        }
    }
    #[cfg(not(target_os = "vita"))]
    fn worker_finished(&self, handle: &thread::JoinHandle<()>, _budget: Duration) -> bool {
        handle.is_finished()
    }
    #[cfg(target_os = "vita")]
    fn worker_finished(&self, _handle: &thread::JoinHandle<()>, budget: Duration) -> bool {
        if !self.state.done.load(Ordering::Acquire) {
            return false;
        }
        let id = self.state.thread_id.load(Ordering::Acquire);
        if id <= 0 {
            return false;
        }
        let mut timeout = budget.as_micros().clamp(1, u32::MAX as u128) as u32;
        unsafe { sceKernelWaitThreadEnd(id, std::ptr::null_mut(), &mut timeout) >= 0 }
    }
}
impl Drop for Console {
    fn drop(&mut self) {
        self.state.stopping.store(true, Ordering::Release);
    }
}
static CONSOLE: OnceLock<Console> = OnceLock::new();
/// Snapshot only: local queue/sink counters are not network delivery receipts.
pub fn stats() -> Option<Stats> {
    CONSOLE.get().map(Console::stats)
}
pub fn write(level: Level, args: fmt::Arguments<'_>) {
    if let Some(c) = CONSOLE.get() {
        c.write(level, args);
    }
}

#[cfg(all(target_os = "vita", any(feature = "media", feature = "native-gxm")))]
mod vita {
    use super::*;
    use std::ffi::c_char;
    #[cfg(feature = "media")]
    use std::ffi::CStr;
    extern "C" {
        fn bg_console_emit(line: *const c_char) -> i32;
        #[cfg(feature = "media")]
        fn bg_console_sdl_install(callback: extern "C" fn(i32, i32, *const c_char));
        #[cfg(feature = "media")]
        fn bg_console_sdl_restore();
    }
    #[cfg(feature = "media")]
    extern "C" fn sdl(category: i32, priority: i32, text: *const c_char) {
        if text.is_null() || priority < 3 {
            return;
        }
        let message = unsafe { CStr::from_ptr(text) }.to_string_lossy();
        let level = if priority >= 5 {
            Level::Error
        } else if priority == 4 {
            Level::Warn
        } else {
            Level::Info
        };
        write(level, format_args!("sdl={category} {message}"));
    }
    pub fn start() {
        if CONSOLE.get().is_some() {
            return;
        }
        if let Ok(console) = Console::start(|line| {
            let mut buf = [0u8; MAX_LINE_BYTES + 1];
            buf[..line.len()].copy_from_slice(line.as_bytes());
            unsafe { bg_console_emit(buf.as_ptr().cast()) }
        }) {
            if CONSOLE.set(console).is_ok() {
                #[cfg(feature = "media")]
                unsafe {
                    bg_console_sdl_install(sdl);
                }
                std::panic::set_hook(Box::new(|info| {
                    write(Level::Error, format_args!("PANIC {info}"))
                }));
                write(
                    Level::Info,
                    format_args!(
                        "BOOT version={} revision=reading-feedback-v4 console=VitaDeck/CatLog",
                        env!("CARGO_PKG_VERSION")
                    ),
                );
            }
        }
    }
    pub fn stop() -> bool {
        if let Some(c) = CONSOLE.get() {
            write(
                Level::Info,
                format_args!("EXIT console={:?} (snapshot before final drain)", c.stats()),
            );
            #[cfg(feature = "media")]
            unsafe {
                bg_console_sdl_restore();
            }
            return c.stop(Duration::from_millis(150));
        }
        true
    }
}
pub fn start() {
    #[cfg(all(target_os = "vita", any(feature = "media", feature = "native-gxm")))]
    vita::start();
}
pub fn stop() -> bool {
    #[cfg(all(target_os = "vita", any(feature = "media", feature = "native-gxm")))]
    return vita::stop();
    #[cfg(not(all(target_os = "vita", any(feature = "media", feature = "native-gxm"))))]
    true
}
