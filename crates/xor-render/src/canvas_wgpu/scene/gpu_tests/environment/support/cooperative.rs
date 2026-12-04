//! 双mode真实Device准入、完成/重放/恢复专项；原独立质量函数沿同exe复用。
use super::super::*;

mod admission;
mod lifecycle;

fn forced(
    device: &wgpu::Device,
    scene: &CanvasSceneSnapshot,
    assets: &crate::production::RenderAssetSnapshot,
    lanes: u32,
) -> WgpuCanvasRenderer {
    // 不用进程选择覆盖显式实验；立即force，随后才绑定场景/资产输入。
    let mut renderer = WgpuCanvasRenderer::with_config(device, FORMAT, 1, support::config());
    renderer
        .scene
        .environment
        .test_force_diffuse_workgroup_lanes(lanes)
        .unwrap();
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    renderer
}

fn mode(renderer: &WgpuCanvasRenderer, lanes: u32) {
    assert_eq!(
        renderer
            .scene
            .environment
            .stats()
            .cook_diffuse_lanes_per_output,
        Some(lanes)
    );
    assert_eq!(
        renderer
            .diagnostics()
            .environment
            .cook_diffuse_lanes_per_output,
        Some(lanes)
    );
}
