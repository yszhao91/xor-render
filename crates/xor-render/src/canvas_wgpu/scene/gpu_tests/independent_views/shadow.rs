//! 同一真实Scene的多张D2阴影：矩阵/mask/slot、主图resize与清空一起验收。
use super::{fixture as f, *};
use crate::canvas_scene::{CanvasLightKind, CanvasSceneLight};

fn read(
    renderer: &WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    slot: usize,
    label: &str,
    nonclear: bool,
) -> Vec<u32> {
    super::super::geometry_paging::shadow_probe::read_family_with_coverage(
        renderer,
        ctx,
        slot as u32,
        label,
        nonclear,
    )
}
fn allocations(renderer: &WgpuCanvasRenderer, requests: &[RenderCanvasRequest]) -> Vec<u64> {
    requests
        .iter()
        .enumerate()
        .map(|(slot, _)| {
            renderer
                .scene
                .shadow_families
                .family_for_view(slot as u32)
                .lease
                .id()
        })
        .collect()
}

#[test]
#[ignore = "真实GPU：共享Scene四独立阴影图与fresh单view、重排resize及空场清深度"]
fn independent_views_real_shadow_families_follow_camera_mask_reorder_resize_and_clear() {
    let ctx = f::context(false);
    let (mut scene, assets) = f::data();
    let mut headlight = CanvasSceneLight::new("headlight", CanvasLightKind::Directional);
    headlight.headlight = true;
    headlight.direction = [-0.42, -0.82, -0.36];
    headlight.intensity = 10_000.0;
    scene.lights.push(headlight);
    let config = ProductionRendererConfig {
        shadow_quality: ShadowQuality::Low,
        ..f::config(false, false, crate::production::SpatialAaMode::Disabled)
    };
    let requests = f::views();
    let mut renderer = f::renderer(&ctx, &scene, &assets, config);
    let capture = f::draw(&mut renderer, &ctx, &requests);
    f::save("e50-shadow-four", &renderer, &capture);
    assert_eq!(renderer.scene.shadow_families.resource_count(), 4);
    assert_eq!(renderer.scene.graph.shadow_families().len(), 4);
    let original_ids = allocations(&renderer, &requests);
    assert_eq!(
        original_ids
            .iter()
            .collect::<std::collections::HashSet<_>>()
            .len(),
        4
    );
    let mut original = Vec::new();
    for (slot, request) in requests.iter().enumerate() {
        let actual = read(
            &renderer,
            &ctx,
            slot,
            &format!("e50-shadow-view-{slot}-actual"),
            slot != 3,
        );
        let mut fresh = f::renderer(&ctx, &scene, &assets, config);
        let reference_capture = f::draw(&mut fresh, &ctx, std::slice::from_ref(request));
        f::equal_rect(
            &format!("e50-shadow-hdr-{slot}"),
            &capture,
            &reference_capture,
            request.rect,
        );
        let reference = read(
            &fresh,
            &ctx,
            0,
            &format!("e50-shadow-view-{slot}-reference"),
            slot != 3,
        );
        assert_eq!(
            actual, reference,
            "每族实际mask和相机主光必须等于fresh单view"
        );
        if slot == 3 {
            assert!(actual.iter().all(|&word| f32::from_bits(word) == 1.0));
        }
        original.push(actual);
    }
    assert_ne!(original[0], original[1], "不同pose主光不能误共享阴影内容");
    let mut reversed = requests.clone();
    reversed.reverse();
    let capture = f::draw(&mut renderer, &ctx, &reversed);
    f::save("e50-shadow-reorder", &renderer, &capture);
    for slot in 0..4 {
        assert_eq!(
            allocations(&renderer, &reversed)[slot],
            original_ids[3 - slot]
        );
        assert_eq!(
            read(
                &renderer,
                &ctx,
                slot,
                &format!("e50-shadow-reorder-{slot}"),
                slot != 0
            ),
            original[3 - slot]
        );
    }
    let resized = super::super::scene_msaa::fixture::encode(
        &mut renderer,
        &ctx,
        [150, 110],
        &requests,
        1,
        true,
        false,
    )
    .unwrap()
    .submit(&ctx);
    assert!(resized.hdr.is_empty());
    assert_eq!(
        allocations(&renderer, &requests),
        original_ids,
        "仅main resize不得换任何阴影owner"
    );
    for (slot, expected) in original.iter().enumerate() {
        assert_eq!(
            read(
                &renderer,
                &ctx,
                slot,
                &format!("e50-shadow-resize-{slot}"),
                slot != 3
            ),
            *expected
        );
    }
    scene.objects.clear();
    renderer.set_scene(&scene);
    f::draw(&mut renderer, &ctx, &requests);
    for slot in 0..4 {
        let clear = read(
            &renderer,
            &ctx,
            slot,
            &format!("e50-shadow-empty-{slot}"),
            false,
        );
        assert!(
            clear.into_iter().all(|word| f32::from_bits(word) == 1.0),
            "空场真实pass必须覆盖清除旧深度"
        );
    }
}
