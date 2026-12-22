use blueglass_native::{
    frame_profile::{Frame, Sampler},
    ui::Page,
};
#[test]
fn windows_keep_page_identity_and_do_not_average_away_stalls() {
    let mut s = Sampler::new(300_000);
    let f = Frame {
        update_us: 1000,
        render_us: 2000,
        present_us: 3000,
        pace_us: 0,
    };
    for _ in 0..9 {
        assert!(s.record(Page::Settings, f).is_none());
    }
    let w = s
        .record(
            Page::Chart,
            Frame {
                render_us: 60_000,
                ..f
            },
        )
        .unwrap();
    assert_eq!(w.page, Page::Settings);
    assert_eq!(w.frames, 9);
    assert_eq!(w.render_us, 18_000);
    assert_eq!(w.max_us, 6000);
    assert_eq!(w.over_50ms, 0);
    let w = s.flush().unwrap();
    assert_eq!(w.page, Page::Chart);
    assert_eq!(w.frames, 1);
    assert_eq!(w.max_us, 64_000);
    assert_eq!(w.over_33ms, 1);
    assert_eq!(w.over_50ms, 1);
    assert!(s.flush().is_none());
}
#[test]
fn interval_is_elapsed_work_and_fps_uses_microseconds() {
    let mut s = Sampler::new(30_000);
    assert!(s
        .record(
            Page::Title,
            Frame {
                render_us: 10_000,
                ..Frame::default()
            }
        )
        .is_none());
    assert!(s
        .record(
            Page::Title,
            Frame {
                render_us: 10_000,
                ..Frame::default()
            }
        )
        .is_none());
    let w = s
        .record(
            Page::Title,
            Frame {
                render_us: 10_000,
                ..Frame::default()
            },
        )
        .unwrap();
    assert_eq!(w.frames, 3);
    assert_eq!(w.fps(), 100.0);
    assert_eq!(w.total_us(), 30_000);
    assert!(s.flush().is_none());
}

use blueglass_native::frame_profile::{Screen, SlowMonitor, AUTO_LOG_INTERVAL_US, SLOW_FRAME_US};
fn screen(page: Page, tab: usize, slot: usize) -> Screen {
    Screen {
        page,
        tab,
        slot_page: slot,
    }
}
fn work(update: u64, render: u64, present: u64, pace: u64) -> Frame {
    Frame {
        update_us: update,
        render_us: render,
        present_us: present,
        pace_us: pace,
    }
}
#[test]
fn default_monitor_is_quiet_on_normal_frames_but_reports_a_real_stall() {
    let mut monitor = SlowMonitor::default();
    let title = screen(Page::Title, 0, 0);
    for now in [0, 16_667, 100_000, 1_000_000] {
        assert!(monitor
            .record(now, title, title, work(1000, 2000, 13000, 0), true)
            .is_none());
    }
    let report = monitor
        .record(1_001_000, title, title, work(1000, 90000, 2000, 0), true)
        .unwrap();
    assert_eq!(report.slow_frames, 1);
    assert_eq!(report.switches, 0);
    assert_eq!(report.worst.frame.render_us, 90000);
    assert_eq!(report.worst.from, title);
    assert_eq!(report.worst.to, title);
    assert_eq!(SLOW_FRAME_US, 50_000);
    assert_eq!(AUTO_LOG_INTERVAL_US, 1_000_000);
}
#[test]
fn page_tab_and_save_pagination_are_switches_even_when_frames_are_fast() {
    let states = [
        screen(Page::Title, 0, 0),
        screen(Page::Settings, 0, 0),
        screen(Page::Settings, 1, 0),
        screen(Page::Save, 0, 0),
        screen(Page::Save, 0, 1),
    ];
    for pair in states.windows(2) {
        let mut monitor = SlowMonitor::default();
        let report = monitor
            .record(20000, pair[0], pair[1], work(1000, 2000, 3000, 0), true)
            .unwrap();
        assert_eq!(report.switches, 1);
        assert_eq!(report.slow_frames, 0);
        assert_eq!(report.last_switch, Some((pair[0], pair[1])));
    }
}
#[test]
fn throttle_keeps_worst_stall_and_last_switch_instead_of_averaging_or_dropping_them() {
    let mut monitor = SlowMonitor::default();
    let title = screen(Page::Title, 0, 0);
    let settings = screen(Page::Settings, 0, 0);
    let music = screen(Page::Music, 0, 0);
    assert!(monitor
        .record(0, title, settings, work(10000, 20000, 30000, 0), true)
        .is_some());
    assert!(monitor
        .record(
            100000,
            settings,
            settings,
            work(1000, 400000, 2000, 0),
            true
        )
        .is_none());
    assert!(monitor
        .record(200000, settings, music, work(2000, 3000, 4000, 0), true)
        .is_none());
    assert!(monitor
        .record(999999, music, music, work(1000, 2000, 10000, 0), true)
        .is_none());
    // A normal frame must flush pending slow work when due, not wait for another stall.
    let report = monitor
        .record(1000000, music, music, work(1000, 2000, 10000, 0), true)
        .unwrap();
    assert_eq!(report.slow_frames, 1);
    assert_eq!(report.switches, 1);
    assert_eq!(report.worst.from, settings);
    assert_eq!(report.worst.to, settings);
    assert_eq!(report.worst.frame.render_us, 400000);
    assert_eq!(report.last_switch, Some((settings, music)));
    assert!(monitor.flush().is_none());
}
#[test]
fn suspend_or_resume_frame_does_not_become_a_giant_ui_stall() {
    let mut monitor = SlowMonitor::default();
    let title = screen(Page::Title, 0, 0);
    assert!(monitor
        .record(60000000, title, title, work(60000000, 0, 0, 0), false)
        .is_none());
    let report = monitor
        .record(60080000, title, title, work(0, 80000, 0, 0), true)
        .unwrap();
    assert_eq!(report.worst.frame.update_us, 0);
    assert_eq!(report.worst.frame.render_us, 80000);
}
#[test]
fn burst_has_bounded_reports_but_accounts_for_all_slow_events_on_exit() {
    let mut monitor = SlowMonitor::default();
    let title = screen(Page::Title, 0, 0);
    let mut reports = Vec::new();
    for i in 0..1000u64 {
        if let Some(r) = monitor.record(i * 10000, title, title, work(0, 51000 + i, 0, 0), true) {
            reports.push(r);
        }
    }
    if let Some(r) = monitor.flush() {
        reports.push(r);
    }
    assert_eq!(reports.iter().map(|r| r.slow_frames).sum::<u64>(), 1000);
    assert!(
        reports.len() <= 11,
        "at most ten interval reports and a final flush"
    );
    assert_eq!(reports.last().unwrap().worst.frame.render_us, 51999);
}
#[cfg(any(feature = "media", feature = "native-frontend"))]
#[test]
fn runtime_can_measure_default_automatic_stalls_without_enabling_detailed_counters() {
    const CHILD: &str = "BG_AUTO_PROFILE_TEST_CHILD";
    if std::env::var_os(CHILD).is_some() {
        let mut profiler =
            blueglass_native::frame_profile::runtime::Profiler::with_modes(false, true);
        assert!(profiler.begin().is_some());
        assert!(profiler.mark().is_some());
        let from = screen(Page::Title, 0, 0);
        let to = screen(Page::Settings, 1, 0);
        let a = std::time::Instant::now();
        let at = |us| Some(a + std::time::Duration::from_micros(us));
        profiler.finish(
            from,
            to,
            true,
            [at(0), at(1000), at(91000), at(93000), at(94000)],
        );
        return;
    }
    // Exercise the REAL native/SDL profiler -> automatic formatter -> host sink
    // in isolation, not just the pure monitor. No file marker or real user data.
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "runtime_can_measure_default_automatic_stalls_without_enabling_detailed_counters",
            "--nocapture",
        ])
        .env(CHILD, "1")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(text.contains("revision=ui-stall-v1"), "{text}");
    assert!(text.contains("PERF UI STALL slow=1 switches=1"), "{text}");
    assert!(text.contains("worst_from=Title"), "{text}");
    assert!(text.contains("worst_to=Settings(tab=1,slot=0)"), "{text}");
    assert!(text.contains("total_ms=94.00"), "{text}");
    assert!(
        text.contains("stage_ms(update/render/present/pace)=1.00/90.00/2.00/1.00"),
        "{text}"
    );
    assert!(
        !text.contains("PERF native page="),
        "detailed mode should remain disabled"
    );
    assert!(
        !text.contains("counters_interval="),
        "SDL counters should remain disabled"
    );
}

#[test]
fn slow_report_keeps_present_wait_and_its_page_pair_and_fits_console_record() {
    let mut monitor = SlowMonitor::default();
    let from = screen(Page::Gallery, 0, 0);
    let to = screen(Page::Viewer, 0, 0);
    let report = monitor
        .record(100000, from, to, work(1200, 2500, 180000, 1700), true)
        .unwrap();
    let text = report.to_string();
    assert!(text.contains("PERF UI STALL slow=1 switches=1"));
    assert!(text.contains("worst_from=Gallery"));
    assert!(text.contains("worst_to=Viewer"));
    assert!(text.contains("total_ms=185.40"));
    assert!(text.contains("stage_ms(update/render/present/pace)=1.20/2.50/180.00/1.70"));
    assert!(text.contains("dominant=present"));
    assert!(text.contains("not GPU timing/FPS"));
    assert!(text.len() + 150 < blueglass_native::diagnostic_log::MAX_LINE_BYTES);
}
#[test]
fn pause_boundary_flushes_real_previous_stall_but_not_the_sleep_duration() {
    let mut monitor = SlowMonitor::default();
    let page = screen(Page::Music, 0, 0);
    assert!(monitor
        .record(0, page, page, work(0, 60000, 0, 0), true)
        .is_some());
    assert!(monitor
        .record(100000, page, page, work(0, 120000, 0, 0), true)
        .is_none());
    let report = monitor
        .record(90000000, page, page, work(90000000, 0, 0, 0), false)
        .unwrap();
    assert_eq!(report.slow_frames, 1);
    assert_eq!(report.worst.frame.render_us, 120000);
    assert_eq!(report.worst.frame.update_us, 0);
    assert!(monitor.flush().is_none());
}
#[test]
fn screen_stamp_tracks_tabs_and_pagination_but_not_selection_focus() {
    let mut ui = blueglass_native::ui::Ui::default();
    let a = Screen::from(&ui);
    ui.focus = 3;
    assert_eq!(
        Screen::from(&ui),
        a,
        "normal selection moves should not spam switch events"
    );
    ui.tab = 1;
    let b = Screen::from(&ui);
    assert_ne!(b, a);
    ui.slot_page = 2;
    assert_ne!(Screen::from(&ui), b);
}
