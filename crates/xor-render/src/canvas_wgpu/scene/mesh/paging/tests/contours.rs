//! 前置原生边打乱页角序时，正式Surface仍须物理corner对齐且原属性逐字保留。
use super::super::{layout::GeometryPageLayout, remap::PageBuilder};
use super::*;

#[test]
fn contour_paging_keeps_native_corner_order_attributes_and_exact_padding_cost() {
    let source = vertices(12);
    let stride = std::mem::size_of::<SceneVertex>() as u64;
    for track in [false, true] {
        let mut page = PageBuilder::with_sources(track, source.len(), u64::MAX).unwrap();
        page.prepare_primitive(&[9, 10])
            .unwrap()
            .append(&source)
            .unwrap();
        let triangle = [3, 4, 5];
        let ticket = page
            .prepare_primitive_with_contours(&triangle, true)
            .unwrap();
        assert_eq!(
            ticket.additional_bytes(),
            4 * (stride + u64::from(track) * 4) + 12,
            "两行原生边之后须计1padding+3真实corner，不得漏原sources预算"
        );
        assert!(!ticket.fits(&GeometryPageLayout::new(5 * stride).unwrap()));
        assert!(ticket.fits(&GeometryPageLayout::new(6 * stride).unwrap()));
        ticket.append(&source).unwrap();
        let result = page.finish();
        assert_eq!(result.indices, [0, 1, 3, 4, 5]);
        assert_eq!(result.vertices.len(), 6);
        assert_eq!(&result.vertices[3..6], &source[3..6]);
        assert_eq!(
            bytemuck::cast_slice::<_, u8>(&result.vertices[3..6]),
            bytemuck::cast_slice::<_, u8>(&source[3..6])
        );
        if track {
            assert_eq!(result.source_vertices.unwrap(), [9, 10, 3, 3, 4, 5]);
        }
    }
}

#[test]
fn contour_paging_preserves_old_edge_and_aliases_conflicting_corner_mapping() {
    let source = vertices(9);
    let mut page = PageBuilder::with_sources(true, source.len(), u64::MAX).unwrap();
    page.prepare_primitive(&[4, 3])
        .unwrap()
        .append(&source)
        .unwrap();
    page.prepare_primitive_with_contours(&[3, 4, 5], true)
        .unwrap()
        .append(&source)
        .unwrap();
    let result = page.finish();
    assert_eq!(
        result.vertices,
        [4usize, 3, 3, 3, 4, 5].map(|index| source[index])
    );
    assert_eq!(result.indices, [0, 1, 3, 4, 5]);
    assert_eq!(result.source_vertices.unwrap(), [4, 3, 3, 3, 4, 5]);
}

#[test]
fn contour_paging_two_pass_budget_covers_mixed_native_then_surface_and_page_splits() {
    let mut line = batch(0..0, 0..2, 0);
    line.primitive = crate::production::RenderPrimitiveBinding::AuthoredLinesNative;
    let mut face = batch(2..8, 8..8, 1);
    face.primitive = crate::production::RenderPrimitiveBinding::SurfaceContours { side_mask: 3 };
    let mut mesh = fixture(12, vec![9, 10, 0, 1, 2, 3, 4, 5], vec![line, face]);
    super::super::pack_with_limit(
        &mut mesh,
        6 * std::mem::size_of::<SceneVertex>() as u64,
        u64::MAX,
    )
    .unwrap();
    assert_eq!(source(&mesh, 0, false), [9, 10]);
    assert_eq!(source(&mesh, 1, true), [0, 1, 2, 3, 4, 5]);
    assert!(mesh.geometry_pages.len() >= 2);
    for bin in &mesh.base_bins {
        if bin.base_batch != 1 {
            continue;
        }
        let page = &mesh.geometry_pages[bin.geometry.page.0 as usize];
        for triangle in page.indices
            [bin.geometry.triangles.start as usize..bin.geometry.triangles.end as usize]
            .as_chunks::<3>()
            .0
        {
            assert_eq!(triangle.map(|at| at % 3), [0, 1, 2]);
        }
    }
}
