//! 部分Count段回到固定Args；MDI与逐项路径保持同bin/页地址和实例真值。
use super::*;
use crate::canvas_wgpu::scene::view_params::columns;
use crate::canvas_wgpu::scene::{
    bounds::SceneAabb,
    draw_count::DrawCountRoute,
    draw_routes::{clip_runs, SceneDrawRoutes},
    mesh::SceneInstance,
    shadow_draw_routes::ShadowDrawRoutes,
};
use rcmg_core::Mat4;

#[test]
fn terrain_patch_clip_mdi_split_preserves_fixed_args_pages_and_discards_partial_count_cache() {
    let mut input = mesh(vec![batch("same-owner", true); 5]);
    input
        .instances
        .push(SceneInstance::new(Mat4::IDENTITY, [1.; 4]));
    for (i, b) in input.batches.iter_mut().enumerate() {
        let x = if i == 1 || i == 4 { 4. } else { 0. };
        b.terrain_patch_bounds = Some(SceneAabb {
            minimum: [x, -0.1, 0.2],
            maximum: [x + 0.1, 0.1, 0.8],
            occlusion_padding: None,
        });
        input.base_bins[i].geometry.triangles = i as u32 * 3..i as u32 * 3 + 3;
    }
    input.indirect_runs = IndirectBatchRuns::build(&input).unwrap();
    let projection = columns(Mat4::IDENTITY);
    let grouped: Vec<_> = ShadowDrawRoutes::for_light(&input, true, Some(projection))
        .map(|r| {
            assert_eq!(
                r.geometry.triangles,
                input.base_bins[r.bins.start as usize].geometry.triangles
            );
            (r.base_batch, r.bins)
        })
        .collect();
    assert_eq!(grouped, vec![(0, 0..1), (2, 2..4)]);
    assert_eq!(
        ShadowDrawRoutes::for_light(&input, false, Some(projection))
            .flat_map(|r| r.bins)
            .collect::<Vec<_>>(),
        vec![0, 2, 3]
    );
    let original = (
        0,
        0..5,
        GeometryPageSlot(0),
        Some((DrawCountRoute::Surface, 0)),
    );
    let clipped: Vec<_> = clip_runs(
        SceneDrawRoutes::Direct,
        &input,
        std::iter::once(original.clone()),
        projection,
    )
    .collect();
    assert_eq!(clipped.len(), 2);
    assert_eq!((clipped[0].0, clipped[0].1.clone()), (0, 0..1));
    assert_eq!((clipped[1].0, clipped[1].1.clone()), (2, 2..4));
    assert!(
        clipped
            .iter()
            .all(|r| r.2 == GeometryPageSlot(0) && r.3.is_none()),
        "部分段不能读取旧Count压缩目录"
    );
    for b in &mut input.batches {
        b.terrain_patch_bounds = None;
    }
    let full: Vec<_> = clip_runs(
        SceneDrawRoutes::Direct,
        &input,
        std::iter::once(original),
        projection,
    )
    .collect();
    assert_eq!(full.len(), 1);
    assert_eq!(full[0].1, 0..5);
    assert!(matches!(full[0].3, Some((DrawCountRoute::Surface, 0))));
}

#[test]
fn terrain_patch_clip_uses_current_instance_transform_and_keeps_unknown_or_wind_motion() {
    let mut input = mesh(vec![batch("source", true)]);
    input.batches[0].terrain_patch_bounds = Some(SceneAabb {
        minimum: [0., 0., 0.2],
        maximum: [0.1, 0.1, 0.8],
        occlusion_padding: None,
    });
    let p = Some(columns(Mat4::IDENTITY));
    assert!(
        crate::canvas_wgpu::scene::mesh::patch_bounds::visible(&input, 0, p),
        "缺少实际实例时不可猜测删除"
    );
    input
        .instances
        .push(SceneInstance::new(Mat4::IDENTITY, [1.; 4]));
    assert!(crate::canvas_wgpu::scene::mesh::patch_bounds::visible(
        &input, 0, p
    ));
    input.instances[0] =
        SceneInstance::new(Mat4::from_translation(rcmg_game::Vec3::X * 4.), [1.; 4]);
    assert!(
        !crate::canvas_wgpu::scene::mesh::patch_bounds::visible(&input, 0, p),
        "当前TRS变化必须立即生效"
    );
    input.batches[0].wind_recipe = Some(0);
    assert!(
        crate::canvas_wgpu::scene::mesh::patch_bounds::visible(&input, 0, p),
        "风的形变范围不由静态rest bound猜测"
    );
}
