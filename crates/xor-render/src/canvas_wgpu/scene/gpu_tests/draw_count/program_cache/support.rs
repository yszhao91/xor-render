//! 只在新合同恢复真实设备上限；旧E59人为cap3夹具保持原样。
use super::*;
use crate::canvas_wgpu::scene::draw_count::DrawCountProgramSnapshot;

pub(super) fn renderer(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
) -> WgpuCanvasRenderer {
    let mut result = f::renderer(context, scene, assets, config, false);
    result.scene.draw_count_limit = context.indexed_indirect_count_support().max_count();
    result
}

pub(super) fn creations(renderer: &WgpuCanvasRenderer) -> u64 {
    renderer
        .scene
        .draw_count_program_cache
        .as_ref()
        .map_or(0, |v| v.program_creation_count())
}

pub(super) fn program(renderer: &WgpuCanvasRenderer) -> DrawCountProgramSnapshot {
    let cache = renderer.scene.draw_count_program_cache.as_ref().unwrap();
    let cached = cache.test_snapshot().expect("真实Count首用后缓存非空");
    let actual = o::count(renderer)
        .expect("此阶段须有实际Count owner")
        .test_program();
    assert!(cached.same_program(&actual));
    cached
}

pub(super) fn empty_cache(renderer: &WgpuCanvasRenderer) {
    assert_eq!(creations(renderer), 0);
    assert!(renderer
        .scene
        .draw_count_program_cache
        .as_ref()
        .and_then(|v| v.test_snapshot())
        .is_none());
}

pub(super) fn no_render(renderer: &mut WgpuCanvasRenderer, context: &Arc<GpuContext>) {
    // 空首次帧没有HDR附件，故只读宿主颜色，不错误要求旧附件已存在。
    crate::canvas_wgpu::scene::gpu_tests::scene_msaa::fixture::encode(
        renderer,
        context,
        f::EXTENT,
        &[],
        1,
        true,
        false,
    )
    .unwrap()
    .submit(context);
}

/// 每个nth A/B样本是相同作者输入；单调有限增源触发真实source replacement。
pub(super) fn cow_scene(base: &CanvasSceneSnapshot, serial: usize) -> CanvasSceneSnapshot {
    let mut scene = base.clone();
    for index in 0..=serial {
        let mut extra = base.objects[0].clone();
        extra.id = format!("e60-cow-source-{index}");
        extra.position = [0.30 + index as f32 * 0.015, 0.8, 0.0];
        scene.objects.push(extra);
    }
    scene
}
