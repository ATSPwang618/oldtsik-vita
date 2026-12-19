use blueglass_native::{
    reading_motion::{Interaction, Motion},
    ui::{title_rect, Page},
    ui_motion::{Motion as UiMotion, Route},
};
fn line(pc: usize, paragraphs: usize, page: usize, latest_start: usize) -> Interaction {
    Interaction {
        pc,
        paragraphs,
        page,
        latest_start,
    }
}
#[test]
fn append_fades_only_previously_latest_rows_and_finishes_at_half() {
    let mut m = Motion::default();
    assert_eq!(m.sample(line(10, 2, 0, 2), 100, true).active_alpha, 255);
    let start = m.sample(line(11, 3, 0, 4), 200, true);
    assert_eq!(start.previous_rows, Some((2, 4)));
    assert_eq!(start.previous_alpha, 255);
    assert_eq!((start.active_alpha, start.active_offset), (192, 2));
    let mid = m.sample(line(11, 3, 0, 4), 290, true);
    assert!(mid.previous_alpha > 128 && mid.previous_alpha < 255);
    assert_eq!(m.sample(line(11, 3, 0, 4), 380, true).previous_alpha, 128);
    assert_eq!(m.sample(line(11, 3, 0, 4), 380, true).active_offset, 0);
}
#[test]
fn page_turn_changes_text_opacity_only_and_is_interruptible() {
    let mut m = Motion::default();
    m.sample(line(10, 2, 0, 2), 0, true);
    let start = m.sample(line(10, 2, 1, 2), 10, true);
    assert_eq!(start.page_alpha, 192);
    assert_eq!(start.active_offset, 0);
    assert!(start.previous_rows.is_none());
    assert_eq!(m.sample(line(10, 2, 1, 2), 230, true).page_alpha, 255);
    let appended = m.sample(line(11, 3, 1, 4), 250, true);
    assert_eq!(appended.previous_rows, Some((2, 4)));
    // Second confirmation must not make older, already-dimming text jump bright.
    let interrupted = m.sample(line(12, 4, 1, 5), 280, true);
    assert_eq!(interrupted.previous_rows, Some((4, 5)));
}
#[test]
fn disabled_skip_restore_and_tick_wrap_do_not_replay_text() {
    let mut m = Motion::default();
    m.sample(line(10, 1, 0, 0), u32::MAX - 80, true);
    m.sample(line(11, 2, 0, 1), u32::MAX - 60, true);
    assert_eq!(m.sample(line(11, 2, 0, 1), 140, true).active_alpha, 255);
    assert_eq!(m.sample(line(12, 3, 0, 2), 150, false).active_alpha, 255);
    assert_eq!(m.sample(line(12, 3, 0, 2), 160, true).active_alpha, 255);
    m.reset();
    assert_eq!(m.sample(line(12, 3, 0, 2), 170, true).active_alpha, 255);
    assert_eq!(
        m.sample(line(5, 1, 0, 0), 180, true).active_alpha,
        255,
        "rollback is settled"
    );
}
#[test]
fn title_geometry_stays_classic_focus_takes_140ms_and_content_travel_is_small() {
    for i in 0..8 {
        let r = title_rect(i);
        assert_eq!(
            (r.x, r.y, r.w, r.h),
            (
                198 + (i % 4) as i32 * 141,
                412 + (i / 4) as i32 * 35,
                139,
                34
            )
        );
    }
    let mut m = UiMotion::default();
    let a = title_rect(0);
    let b = title_rect(1);
    m.focus(a, 0, true);
    m.focus(b, 10, true);
    assert!(
        m.focus(b, 120, true).x < b.x,
        "not finished at old 110ms duration"
    );
    assert_eq!(m.focus(b, 150, true).x, b.x);
    m.sample(Route::new(Page::Settings, 0, 0), 0, true);
    assert!(
        m.sample(Route::new(Page::Settings, 1, 0), 10, true)
            .offset
            .abs()
            <= 5
    );
}
