use blueglass_native::{
    ui::{gallery_rect, save_rect, Page},
    ui_motion::{Motion, Route},
};
#[test]
fn save_slots_keep_four_non_overlapping_touch_targets() {
    for i in 0..4 {
        let r = save_rect(i);
        assert_eq!((r.w, r.h), (340, 146));
        assert!(r.x >= 100 && r.x + r.w <= 860 && r.y >= 90 && r.y + r.h < 480);
        for j in i + 1..4 {
            let s = save_rect(j);
            assert!(!(r.x < s.x + s.w && s.x < r.x + r.w && r.y < s.y + s.h && s.y < r.y + r.h));
        }
        assert!(r.contains(r.x + 10, r.y + 10));
    }
}
#[test]
fn gallery_has_three_columns_and_two_rows_with_room_for_pagination() {
    use blueglass_native::ui::{gallery_category_rect, gallery_page_rect, INTERIOR_BACK};
    let categories = gallery_category_rect(0);
    assert!(categories.y - INTERIOR_BACK.y - INTERIOR_BACK.h >= 12);
    assert!(gallery_rect(0).y - categories.y - categories.h >= 12);
    assert!(gallery_page_rect(false).y - gallery_rect(5).y - gallery_rect(5).h >= 18);
    for i in 0..6 {
        let card = gallery_rect(i);
        assert!((265..=290).contains(&card.w));
        assert!(card.x >= 40 && card.x + card.w <= 920);
        assert!(card.y >= 106 && card.y + card.h < gallery_page_rect(false).y);
        assert_eq!(card.y, gallery_rect(i / 3 * 3).y);
        assert_eq!(card.x, gallery_rect(i % 3).x);
        if i % 3 > 0 {
            let left = gallery_rect(i - 1);
            assert!(left.x + left.w < card.x);
        }
    }
    assert!(gallery_rect(0).y + gallery_rect(0).h < gallery_rect(3).y);
}
#[test]
fn transitions_are_bounded_interruptible_and_honor_motion_off() {
    let mut m = Motion::default();
    let a = Route::new(Page::Title, 0, 0);
    let b = Route::new(Page::Settings, 0, 0);
    assert_eq!(m.sample(a, 10, true).alpha, 255);
    let first = m.sample(b, 20, true);
    assert!(first.changed);
    assert_eq!(first.alpha, 0);
    let mid = m.sample(b, 120, true);
    assert!((100..=155).contains(&mid.alpha));
    let c = Route::new(Page::Settings, 1, 0);
    assert!(m.sample(c, 130, true).changed);
    assert_eq!(m.sample(c, 400, true).alpha, 255);
    assert_eq!(m.sample(a, 410, false).alpha, 255);
    assert_eq!(m.sample(a, 420, true).alpha, 255);
}
#[test]
fn tick_wrap_and_focus_interpolation_finish_without_blocking() {
    let mut m = Motion::default();
    let a = Route::new(Page::Save, 0, 0);
    m.sample(a, u32::MAX - 50, true);
    m.sample(Route::new(Page::Load, 0, 0), u32::MAX - 40, true);
    assert_eq!(m.sample(Route::new(Page::Load, 0, 0), 200, true).alpha, 255);
    let first = save_rect(0);
    let next = save_rect(1);
    assert_eq!(m.focus(first, 0, true).x, first.x);
    assert_eq!(m.focus(next, 10, true).x, first.x);
    let mid = m.focus(next, 65, true);
    assert!(mid.x > first.x && mid.x < next.x);
    assert_eq!(m.focus(next, 200, true).x, next.x);
    assert_eq!(m.focus(first, 210, false).x, first.x);
}

#[test]
fn motion_distinguishes_content_navigation_and_overlay_roles() {
    use blueglass_native::ui_motion::Style;
    let mut m = Motion::default();
    let settings = |tab| Route::new(Page::Settings, tab, 0);
    let about = blueglass_native::ui::SETTINGS_ABOUT_TAB;
    m.sample(settings(about), 10, true);
    assert_eq!(m.sample(settings(0), 20, true).style, Style::Content);
    assert!(m.sample(settings(0), 90, true).offset > 0);
    m.sample(settings(about), 300, true);
    assert!(m.sample(settings(about), 350, true).offset < 0);
    assert_eq!(
        m.sample(Route::new(Page::Confirm, 0, 0), 600, true).style,
        Style::Dialog
    );
    assert_eq!(
        m.sample(Route::new(Page::Reading, 0, 0), 1000, true).style,
        Style::Dialog
    );
    assert_eq!(
        m.sample(Route::new(Page::Pause, 0, 0), 1300, true).style,
        Style::Pause
    );
    assert_eq!(
        m.sample(Route::new(Page::Gallery, 0, 0), 1700, true).style,
        Style::Dissolve
    );
    assert_eq!(
        m.sample(Route::new(Page::Viewer, 0, 0), 2050, true).style,
        Style::GalleryOpen
    );
    assert_eq!(
        m.sample(Route::new(Page::Gallery, 0, 0), 2400, true).style,
        Style::GalleryClose
    );
}

#[test]
fn footer_controls_are_on_one_row_and_do_not_overlap() {
    use blueglass_native::ui::{gallery_page_rect, quick_slot_rect};
    let left = gallery_page_rect(false);
    let right = gallery_page_rect(true);
    let quick = quick_slot_rect();
    assert!(left.y >= 498);
    assert_eq!((left.y, left.h), (right.y, right.h));
    assert_eq!((left.y, left.h), (quick.y, quick.h));
    assert!(left.x + left.w < right.x && right.x + right.w <= 920);
}
