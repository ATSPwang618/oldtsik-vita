use blueglass_native::render2d::{
    Blend, Color, Encoder, Error, Filter, Rect, TextureId, Vertex, MAX_QUADS,
};
fn bounds() -> Rect {
    Rect::new(0.0, 0.0, 960.0, 544.0)
}
#[test]
fn compatible_adjacent_quads_merge_but_order_and_state_changes_do_not() {
    let mut e = Encoder::new(960, 544).unwrap();
    let r = Rect::new(0.0, 0.0, 20.0, 20.0);
    e.fill(r, Color::WHITE, Blend::Alpha).unwrap();
    e.fill(r, Color::rgba(10, 20, 30, 40), Blend::Alpha)
        .unwrap();
    assert_eq!(e.batches().len(), 1);
    assert_eq!(e.batches()[0].quads, 2);
    e.image(
        TextureId(7),
        (64, 64),
        r,
        r,
        Color::WHITE,
        Blend::Alpha,
        Filter::Linear,
    )
    .unwrap();
    e.image(
        TextureId(7),
        (64, 64),
        r,
        r,
        Color::WHITE,
        Blend::Alpha,
        Filter::Nearest,
    )
    .unwrap();
    e.fill(r, Color::WHITE, Blend::Replace).unwrap();
    e.fill(r, Color::WHITE, Blend::Alpha).unwrap();
    assert_eq!(e.batches().len(), 5);
    assert_eq!(e.batches().iter().map(|b| b.quads).sum::<u32>(), 6);
    assert_eq!(e.vertices().len(), 24);
}
#[test]
fn clipping_keeps_exact_edges_and_interpolates_uv_without_changing_colour() {
    let mut e = Encoder::new(960, 544).unwrap();
    e.set_clip(Some(Rect::new(20.0, 10.0, 30.0, 20.0))).unwrap();
    e.image(
        TextureId(2),
        (100, 100),
        Rect::new(0.0, 0.0, 100.0, 100.0),
        Rect::new(0.0, 0.0, 100.0, 100.0),
        Color::rgba(1, 2, 3, 4),
        Blend::Alpha,
        Filter::Linear,
    )
    .unwrap();
    let v = e.vertices();
    assert_eq!(v.len(), 4);
    assert_eq!((v[0].x, v[0].y, v[0].u, v[0].v), (20.0, 10.0, 0.2, 0.1));
    assert_eq!((v[3].x, v[3].y, v[3].u, v[3].v), (50.0, 30.0, 0.5, 0.3));
    assert!(v.iter().all(|v| v.color == [1, 2, 3, 4]));
    e.set_clip(Some(Rect::new(1200.0, 0.0, 10.0, 10.0)))
        .unwrap();
    e.fill(bounds(), Color::WHITE, Blend::Alpha).unwrap();
    assert_eq!(e.vertices().len(), 4);
    e.set_clip(None).unwrap();
    e.fill(
        Rect::new(-5.0, -5.0, 10.0, 10.0),
        Color::WHITE,
        Blend::Alpha,
    )
    .unwrap();
    assert_eq!((e.vertices()[4].x, e.vertices()[4].y), (0.0, 0.0));
}
#[test]
fn rejects_bad_geometry_and_texture_rects_without_partial_commands() {
    let mut e = Encoder::new(960, 544).unwrap();
    assert_eq!(
        e.fill(
            Rect::new(f32::NAN, 0.0, 1.0, 1.0),
            Color::WHITE,
            Blend::Alpha
        ),
        Err(Error::InvalidRect)
    );
    assert_eq!(
        e.fill(Rect::new(0.0, 0.0, -1.0, 1.0), Color::WHITE, Blend::Alpha),
        Err(Error::InvalidRect)
    );
    assert_eq!(
        e.image(
            TextureId(1),
            (2, 2),
            Rect::new(0.0, 0.0, 3.0, 1.0),
            bounds(),
            Color::WHITE,
            Blend::Alpha,
            Filter::Nearest
        ),
        Err(Error::InvalidSource)
    );
    e.fill(Rect::new(1.0, 1.0, 0.0, 4.0), Color::WHITE, Blend::Alpha)
        .unwrap();
    assert!(e.vertices().is_empty());
    assert!(e.batches().is_empty());
}
#[test]
fn fixed_capacity_fails_before_mutating_an_existing_batch() {
    let mut e = Encoder::new(960, 544).unwrap();
    let r = Rect::new(0.0, 0.0, 1.0, 1.0);
    for _ in 0..MAX_QUADS {
        e.fill(r, Color::WHITE, Blend::Alpha).unwrap();
    }
    assert_eq!(e.fill(r, Color::WHITE, Blend::Alpha), Err(Error::Full));
    assert_eq!(e.vertices().len(), MAX_QUADS * 4);
    assert_eq!(e.batches()[0].quads as usize, MAX_QUADS);
    e.clear_commands();
    assert!(e.vertices().is_empty());
    assert!(e.batches().is_empty());
}
#[test]
fn rounded_rect_is_one_batch_and_failure_rolls_back() {
    let mut e = Encoder::new(960, 544).unwrap();
    e.rounded(
        Rect::new(20.0, 20.0, 200.0, 80.0),
        16,
        Color::WHITE,
        Blend::Alpha,
    )
    .unwrap();
    assert_eq!(e.batches().len(), 1);
    assert!(e.batches()[0].quads > 1);
    assert!(e
        .vertices()
        .iter()
        .all(|v| v.x >= 20.0 && v.x <= 220.0 && v.y >= 20.0 && v.y <= 100.0));
    let r = Rect::new(0.0, 0.0, 1.0, 1.0);
    while e.vertices().len() / 4 < MAX_QUADS - 1 {
        e.fill(r, Color::WHITE, Blend::Alpha).unwrap();
    }
    let old = e.vertices().len();
    let q = e.batches()[0].quads;
    assert_eq!(
        e.rounded(
            Rect::new(20.0, 20.0, 200.0, 80.0),
            16,
            Color::WHITE,
            Blend::Alpha
        ),
        Err(Error::Full)
    );
    assert_eq!(e.vertices().len(), old);
    assert_eq!(e.batches()[0].quads, q);
}
#[test]
fn ffi_layout_and_invalid_surface_dimensions_are_explicit() {
    assert_eq!(std::mem::size_of::<Vertex>(), 20);
    assert_eq!(std::mem::align_of::<Vertex>(), 4);
    assert!(Encoder::new(0, 544).is_err());
    assert!(Encoder::new(4097, 544).is_err());
    assert_eq!(Color::rgba(1, 2, 3, 4).0, [1, 2, 3, 4]);
}

#[test]
fn fractional_clipping_uvs_remain_finite_and_within_the_texture() {
    let mut encoder = Encoder::new(960, 544).unwrap();
    for n in 1..4096u32 {
        encoder.clear_commands();
        encoder
            .set_clip(Some(Rect::new(17.25, 10.125, 244.5, 133.375)))
            .unwrap();
        encoder
            .image(
                TextureId(1),
                (n, n),
                Rect::new(0.0, 0.0, n as f32, n as f32),
                Rect::new(-0.25, -0.125, 333.333, 211.111),
                Color::WHITE,
                Blend::Alpha,
                Filter::Linear,
            )
            .unwrap();
        assert!(encoder.vertices().iter().all(|v| v.u.is_finite()
            && v.v.is_finite()
            && (0.0..=1.0).contains(&v.u)
            && (0.0..=1.0).contains(&v.v)));
    }
}
#[test]
fn batch_abi_has_no_pointer_sized_fields_or_hidden_padding() {
    use blueglass_native::render2d::Batch;
    assert_eq!(std::mem::size_of::<Batch>(), 20);
    assert_eq!(std::mem::offset_of!(Batch, texture), 0);
    assert_eq!(std::mem::offset_of!(Batch, blend), 4);
    assert_eq!(std::mem::offset_of!(Batch, filter), 8);
    assert_eq!(std::mem::offset_of!(Batch, first_quad), 12);
    assert_eq!(std::mem::offset_of!(Batch, quads), 16);
    assert_eq!(std::mem::offset_of!(Vertex, color), 16);
}

#[test]
fn append_combines_owned_geometry_without_reclipping_and_is_atomic_on_overflow() {
    let mut a = Encoder::new(960, 544).unwrap();
    let mut b = Encoder::new(960, 544).unwrap();
    a.fill(Rect::new(0.0, 0.0, 2.0, 2.0), Color::WHITE, Blend::Alpha)
        .unwrap();
    b.fill(Rect::new(10.0, 20.0, 3.0, 4.0), Color::WHITE, Blend::Alpha)
        .unwrap();
    a.set_clip(Some(Rect::new(0.0, 0.0, 1.0, 1.0))).unwrap();
    a.append(&b).unwrap();
    assert_eq!(a.vertices().len(), 8);
    assert_eq!(a.batches().len(), 1);
    assert_eq!(a.batches()[0].quads, 2);
    assert_eq!(a.vertices()[4].x, 10.0);
    assert_eq!(
        a.append(&Encoder::new(10, 10).unwrap()),
        Err(Error::InvalidDimensions)
    );
    a.set_clip(None).unwrap();
    for _ in 2..MAX_QUADS {
        a.fill(Rect::new(1.0, 1.0, 2.0, 2.0), Color::WHITE, Blend::Alpha)
            .unwrap();
    }
    let batch = a.batches()[0];
    assert_eq!(a.append(&b), Err(Error::Full));
    assert_eq!(a.vertices().len(), MAX_QUADS * 4);
    assert_eq!(a.batches()[0], batch);
}
