use blueglass_native::diagnostic_log::{Console, Level, MAX_LINE_BYTES, QUEUE_CAPACITY};
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

// Contention is intentionally allowed to drop records. Tests that inspect a
// specific record retry submission rather than depending on worker scheduling.
fn submit(console: &Console, level: Level, args: std::fmt::Arguments<'_>) {
    let start = Instant::now();
    while !console.write(level, args) {
        assert!(start.elapsed() < Duration::from_secs(1));
        std::thread::yield_now();
    }
}

#[test]
fn formats_utf8_without_controls_or_debug_spam() {
    let output = Arc::new(Mutex::new(Vec::new()));
    let sink = output.clone();
    let console = Console::start(move |line| {
        sink.lock().unwrap().push(line.to_owned());
        1
    })
    .unwrap();
    submit(&console, Level::Info, format_args!("BOOT version=0.1.0"));
    submit(
        &console,
        Level::Warn,
        format_args!("{}\r\nFORGED\t\u{1b}%n", "月".repeat(1000)),
    );
    console.write(Level::Debug, format_args!("per-frame spam"));
    assert!(console.stop(Duration::from_secs(1)));
    let rows = output.lock().unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows[0].starts_with("[TSUKIHIME-2000] "));
    assert!(rows[0].contains(" INFO BOOT version=0.1.0"));
    for line in rows.iter() {
        assert!(line.len() <= MAX_LINE_BYTES);
        assert!(line.ends_with('\n'));
        assert!(!line[..line.len() - 1].chars().any(char::is_control));
    }
    assert!(rows[1].contains("[truncated]"));
    assert!(!console.write(Level::Info, format_args!("after stop")));
}

#[test]
fn sanitizes_short_controls_and_reports_sink_failures() {
    let output = Arc::new(Mutex::new(Vec::new()));
    let sink = output.clone();
    let console = Console::start(move |line| {
        sink.lock().unwrap().push(line.to_owned());
        -1
    })
    .unwrap();
    submit(
        &console,
        Level::Error,
        format_args!("bad\r\nentry\t\u{1b}%n"),
    );
    assert!(console.stop(Duration::from_secs(1)));
    let rows = output.lock().unwrap();
    assert!(rows[0].contains(" ERROR bad  entry  %n\n"));
    let stats = console.stats();
    assert_eq!(stats.accepted, 1);
    assert_eq!(stats.completed, 1);
    assert_eq!(stats.write_failures, 1);
}

#[test]
fn blocked_sink_never_holds_producers_or_exit_and_overflow_is_counted() {
    let gate = Arc::new((Mutex::new(false), Condvar::new()));
    let worker_gate = gate.clone();
    let (entered, rx) = mpsc::channel();
    let console = Console::start(move |_| {
        let _ = entered.send(());
        let (lock, signal) = &*worker_gate;
        let mut open = lock.lock().unwrap();
        while !*open {
            open = signal.wait(open).unwrap();
        }
        1
    })
    .unwrap();
    submit(&console, Level::Info, format_args!("block output"));
    rx.recv_timeout(Duration::from_secs(1)).unwrap();
    let start = Instant::now();
    for i in 0..QUEUE_CAPACITY + 30 {
        console.write(Level::Warn, format_args!("item={i}"));
    }
    let stats = console.stats();
    assert_eq!(stats.accepted as usize, QUEUE_CAPACITY + 1);
    assert_eq!(stats.dropped, 30);
    assert!(!console.stop(Duration::from_millis(10)));
    assert!(start.elapsed() < Duration::from_secs(1));
    let (lock, signal) = &*gate;
    *lock.lock().unwrap() = true;
    signal.notify_all();
    assert!(console.stop(Duration::from_secs(1)));
    assert_eq!(console.stats().completed as usize, QUEUE_CAPACITY + 1);
}

#[test]
fn concurrent_producers_keep_records_whole_and_account_for_losses() {
    let output = Arc::new(Mutex::new(Vec::new()));
    let sink = output.clone();
    let console = Arc::new(
        Console::start(move |line| {
            sink.lock().unwrap().push(line.to_owned());
            1
        })
        .unwrap(),
    );
    std::thread::scope(|scope| {
        for id in 0..4 {
            let c = console.clone();
            scope.spawn(move || {
                for i in 0..300 {
                    c.write(Level::Info, format_args!("producer={id} item={i}"));
                }
            });
        }
    });
    assert!(console.stop(Duration::from_secs(1)));
    let stats = console.stats();
    assert_eq!(stats.accepted + stats.dropped, 1200);
    assert_eq!(stats.accepted, stats.completed);
    assert_eq!(output.lock().unwrap().len() as u32, stats.completed);
}

#[cfg(feature = "test-input")]
#[test]
fn sdl_bridge_forwards_levels_and_restores_previous_output() {
    use std::ffi::{c_char, c_void, CStr};
    use std::sync::atomic::{AtomicU32, Ordering};
    static ROWS: Mutex<Vec<(i32, i32, String)>> = Mutex::new(Vec::new());
    static PREVIOUS: AtomicU32 = AtomicU32::new(0);
    type Output = unsafe extern "C" fn(*mut c_void, i32, i32, *const c_char);
    extern "C" {
        fn bg_console_sdl_install(callback: extern "C" fn(i32, i32, *const c_char));
        fn bg_console_sdl_restore();
        fn SDL_LogGetOutputFunction(callback: *mut Option<Output>, userdata: *mut *mut c_void);
        fn SDL_LogSetOutputFunction(callback: Option<Output>, userdata: *mut c_void);
        fn SDL_LogSetPriority(category: i32, priority: i32);
        fn SDL_LogGetPriority(category: i32) -> i32;
        fn SDL_LogMessage(category: i32, priority: i32, format: *const c_char, ...);
    }
    extern "C" fn capture(category: i32, priority: i32, message: *const c_char) {
        ROWS.lock().unwrap().push((
            category,
            priority,
            unsafe { CStr::from_ptr(message) }
                .to_string_lossy()
                .into_owned(),
        ));
    }
    unsafe extern "C" fn previous(_: *mut c_void, _: i32, _: i32, _: *const c_char) {
        PREVIOUS.fetch_add(1, Ordering::Relaxed);
    }
    unsafe {
        let mut old = None;
        let mut userdata = std::ptr::null_mut();
        SDL_LogGetOutputFunction(&mut old, &mut userdata);
        let priority = SDL_LogGetPriority(0);
        SDL_LogSetOutputFunction(Some(previous), std::ptr::null_mut());
        SDL_LogSetPriority(0, 1);
        bg_console_sdl_install(capture);
        bg_console_sdl_install(capture); // Repeated installation must not capture itself.
        SDL_LogMessage(0, 2, c"debug ignored".as_ptr());
        SDL_LogMessage(0, 3, c"video active".as_ptr());
        SDL_LogMessage(0, 4, c"video fallback 100%%".as_ptr());
        SDL_LogMessage(0, 5, c"decoder failed".as_ptr());
        bg_console_sdl_restore();
        bg_console_sdl_restore();
        SDL_LogMessage(0, 4, c"previous output".as_ptr());
        SDL_LogSetOutputFunction(old, userdata);
        SDL_LogSetPriority(0, priority);
    }
    assert_eq!(PREVIOUS.load(Ordering::Relaxed), 1);
    let rows = ROWS.lock().unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0], (0, 3, "video active".into()));
    assert_eq!(rows[1], (0, 4, "video fallback 100%".into()));
    assert_eq!(rows[2], (0, 5, "decoder failed".into()));
}

#[test]
fn stop_joins_worker_tls_cleanup_before_reporting_shutdown_complete() {
    use std::sync::atomic::{AtomicBool, Ordering};
    static TLS_FINISHED: AtomicBool = AtomicBool::new(false);
    struct ThreadTail;
    impl Drop for ThreadTail {
        fn drop(&mut self) {
            std::thread::sleep(Duration::from_millis(35));
            TLS_FINISHED.store(true, Ordering::Release);
        }
    }
    thread_local! { static TAIL: ThreadTail = const { ThreadTail }; }
    TLS_FINISHED.store(false, Ordering::Release);
    let console = Console::start(|_| {
        TAIL.with(|_| ());
        1
    })
    .unwrap();
    submit(&console, Level::Info, format_args!("exit ownership"));
    assert!(console.stop(Duration::from_secs(1)));
    assert!(
        TLS_FINISHED.load(Ordering::Acquire),
        "queue drained is not pthread/TLS cleanup completion; process exit can race teardown"
    );
}

#[test]
fn stop_does_not_report_within_budget_if_worker_tls_cleanup_exceeds_it() {
    use std::sync::atomic::{AtomicBool, Ordering};
    static TLS_STARTED: AtomicBool = AtomicBool::new(false);
    struct SlowTail;
    impl Drop for SlowTail {
        fn drop(&mut self) {
            TLS_STARTED.store(true, Ordering::Release);
            std::thread::sleep(Duration::from_millis(200));
        }
    }
    thread_local! {static SLOW:SlowTail=const{SlowTail};}
    let console = Console::start(|_| {
        SLOW.with(|_| ());
        1
    })
    .unwrap();
    submit(
        &console,
        Level::Info,
        format_args!("bounded thread teardown"),
    );
    assert!(
        !console.stop(Duration::from_millis(10)),
        "do not claim shutdown while TLS cleanup is still active"
    );
    assert!(console.stop(Duration::from_secs(2)));
    assert!(TLS_STARTED.load(Ordering::Acquire));
}
