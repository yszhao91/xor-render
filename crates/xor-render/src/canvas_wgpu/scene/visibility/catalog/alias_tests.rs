//! alias只增加Args/catalog，不增加来源扫描和空间树；错误owner在准入前拒绝。
use super::{plan::VisibilityMeshPlan, tests::fixture};
use crate::canvas_wgpu::scene::{mesh::paging, visibility::IndirectIndexMode};

#[test]
fn physical_aliases_share_original_source_domain_and_spatial_tree() {
    let (bounds, mut mesh) = fixture(65);
    let original = VisibilityMeshPlan::new(
        &wgpu::Limits::default(),
        &mesh,
        &bounds,
        256,
        u64::MAX,
        true,
    )
    .unwrap();
    paging::pack(&mut mesh, 216).unwrap(); // 3×72B，每页仍只准完整三角。
    let aliases = VisibilityMeshPlan::new(
        &wgpu::Limits::default(),
        &mesh,
        &bounds,
        256,
        u64::MAX,
        true,
    )
    .unwrap();
    assert!(mesh.base_bins.len() > mesh.batches.len());
    assert_eq!(aliases.layout.candidates, 65);
    assert_eq!(aliases.layout.sizes[0], original.layout.sizes[0]);
    assert_eq!(aliases.layout.scan.bytes, original.layout.scan.bytes);
    assert_eq!(
        aliases.tree.as_ref().unwrap().gpu_bytes(),
        original.tree.as_ref().unwrap().gpu_bytes()
    );
    for (owner, span) in mesh.base_fragments.iter().enumerate() {
        let sources = &mesh.batches[owner].instances;
        for row in &aliases.catalog[span.start as usize..span.end as usize] {
            assert_eq!(&row[..2], &[sources.start, sources.end]);
        }
    }
}

#[test]
fn aliases_reject_wrong_owner_nonadjacent_span_and_forged_page_extent() {
    for corrupt in 0..4 {
        let (bounds, mut mesh) = fixture(5);
        paging::pack(&mut mesh, 216).unwrap(); // 3×72B，每页仍只准完整三角。
        match corrupt {
            0 => mesh.base_bins[0].base_batch = 1,
            1 => mesh.base_fragments[1].start -= 1,
            2 => mesh.base_bins[0].geometry.page.0 = u32::MAX,
            3 => mesh.page_extents[0].indices += 1,
            _ => unreachable!(),
        }
        assert!(
            VisibilityMeshPlan::new(
                &wgpu::Limits::default(),
                &mesh,
                &bounds,
                256,
                u64::MAX,
                true
            )
            .is_err()
        );
    }
}

#[test]
fn global_args_u32_guard_precedes_large_descriptor_limits() {
    let bins = u64::from(u32::MAX) / (2 * crate::canvas_wgpu::scene::MAX_VIEWPORTS as u64) + 1;
    let error = super::layout::VisibilityLayout::new_with_mode(
        &wgpu::Limits::default(),
        1,
        bins,
        256,
        IndirectIndexMode::GlobalFirstInstance,
    )
    .err()
    .unwrap();
    assert!(matches!(
        error,
        crate::canvas_wgpu::CanvasRenderError::SceneBufferCapacityExceeded {
            resource: "GPU 间接参数 u32 空间",
            ..
        }
    ));
}
