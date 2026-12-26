//! 实际Compute→全局first_instance→多绘制消费者，与旧动态base路径逐字节对照。
use super::*;

mod data;
mod lod;
mod visibility;

#[test]
#[ignore = "真实GPU：连续多几何MDI、双view/CAD、Mask/Blend、tri/edge与1×/4×Color/HDR"]
fn visibility_multi_geometry_global_args_match_legacy_color_hdr_and_ordered_routes() {
    let context = fixture::context();
    let scene = data::scene();
    let assets = RenderAssetSnapshot::default();
    let requests = fixture::views();
    for (phase, style, msaa) in [
        (
            "shaded",
            CanvasDisplayStyle::Shaded,
            SceneMsaaMode::Disabled,
        ),
        (
            "edges",
            CanvasDisplayStyle::ShadedEdges,
            SceneMsaaMode::Disabled,
        ),
        (
            "wireframe",
            CanvasDisplayStyle::Wireframe,
            SceneMsaaMode::Disabled,
        ),
        (
            "shaded4x",
            CanvasDisplayStyle::Shaded,
            SceneMsaaMode::Msaa4x,
        ),
    ] {
        let mut actual = fixture::renderer(
            &context,
            &scene,
            &assets,
            fixture::config(false, true, msaa),
        );
        let mut legacy = fixture::renderer(
            &context,
            &scene,
            &assets,
            fixture::config(false, false, msaa),
        );
        actual.set_display_style(style);
        legacy.set_display_style(style);
        let output = fixture::draw(&mut actual, &context, &requests);
        let reference = fixture::draw(&mut legacy, &context, &requests);
        let label = format!("mdi-visible-{phase}");
        fixture::equal(&label, &output, &reference);
        submission(&label, &actual, &legacy);
        visibility::verify(&context, &actual, true, &format!("{label}-actual"));
        visibility::verify(&context, &legacy, false, &format!("{label}-legacy"));
        // Blend保持独立排序消费者，不能被不透明冷run吸入或丢失。
        assert_eq!(actual.scene.mesh.transparent.len(), 2);
        for run in &actual.scene.mesh.indirect_runs.visible.surface {
            for bin in run.bins.clone() {
                assert_ne!(
                    actual.scene.mesh.batches[bin as usize]
                        .material
                        .surface
                        .alpha_mode,
                    crate::production::RenderAlphaMode::Blend
                );
            }
        }
        assert!(
            actual
                .scene
                .mesh
                .indirect_runs
                .visible
                .surface
                .iter()
                .any(|run| run.bins.end - run.bins.start >= 3),
            "实际至少三种几何同状态连续合批"
        );
    }
}

#[test]
#[ignore = "真实GPU：实际两层LOD全局候选段、非零view起点、tri/edge及旧路径Color/HDR"]
fn lod_two_levels_global_args_and_nonzero_view_offset_match_legacy_color_hdr() {
    let context = fixture::context();
    let assets = super::super::lod::fixture::assets();
    let scene = super::super::lod::fixture::scene();
    let requests = fixture::views();
    let mut actual = fixture::renderer(
        &context,
        &scene,
        &assets,
        fixture::config(true, true, SceneMsaaMode::Disabled),
    );
    let mut legacy = fixture::renderer(
        &context,
        &scene,
        &assets,
        fixture::config(true, false, SceneMsaaMode::Disabled),
    );
    for (phase, style) in [
        ("shaded", CanvasDisplayStyle::Shaded),
        ("edges", CanvasDisplayStyle::ShadedEdges),
    ] {
        actual.set_display_style(style);
        legacy.set_display_style(style);
        let output = fixture::draw(&mut actual, &context, &requests);
        let reference = fixture::draw(&mut legacy, &context, &requests);
        let label = format!("mdi-lod-{phase}");
        fixture::equal(&label, &output, &reference);
        submission(&label, &actual, &legacy);
        lod::verify(&context, &actual, true, &format!("{label}-actual"));
        lod::verify(&context, &legacy, false, &format!("{label}-legacy"));
        assert!(
            actual
                .scene
                .mesh
                .indirect_runs
                .lod
                .surface
                .iter()
                .any(|run| run.bins.end - run.bins.start > 1),
            "两层LOD须实际合为多条Args消费者"
        );
    }
}

fn submission(label: &str, actual: &WgpuCanvasRenderer, legacy: &WgpuCanvasRenderer) {
    fixture::diagnostics(&format!("{label}-actual"), actual);
    fixture::diagnostics(&format!("{label}-legacy"), legacy);
    assert!(actual.diagnostics().capabilities.gpu_multi_draw);
    let work = actual.diagnostics().work;
    // 支持计数间接绘制的设备可压实同一组参数。分别检查固定组与计数组，
    // 计数组报告的是可用参数上限，不能把它当作 GPU 实际绘制的几何数量。
    let fixed = work.multi_draw_indexed_indirect_calls;
    let counted = work.multi_draw_indexed_indirect_count_calls;
    assert!(fixed + counted > 0, "{label}须真实调用多绘制API");
    assert!(work.multi_draw_argument_commands >= u64::from(fixed) * 2);
    assert!(work.multi_draw_count_max_argument_commands >= u64::from(counted) * 2);
    let reference = legacy.diagnostics().work;
    assert!(work.indirect_indexed_draw_calls < reference.indirect_indexed_draw_calls);
    assert_eq!(reference.multi_draw_indexed_indirect_calls, 0);
    assert_eq!(reference.multi_draw_argument_commands, 0);
    assert_eq!(reference.multi_draw_indexed_indirect_count_calls, 0);
    assert_eq!(reference.multi_draw_count_max_argument_commands, 0);
}

fn words(context: &Arc<GpuContext>, buffer: &wgpu::Buffer, label: &str) -> Vec<u32> {
    let result = super::super::visibility::read_buffer(
        context.device(),
        context.queue(),
        buffer,
        0,
        buffer.size(),
    );
    super::super::image::save(label, "u32", bytemuck::cast_slice(&result));
    result
}
