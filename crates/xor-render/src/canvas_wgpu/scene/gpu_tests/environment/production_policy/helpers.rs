//! 四个能力边界的预选期待来自部署合同；图像参考显式force，不调用生产选择函数。
use super::*;
use crate::production::RenderAssetSnapshot;

pub(super) struct Case {
    pub name: &'static str,
    pub limits: wgpu::Limits,
    pub lanes: u32,
    pub recipe_count: u32,
}

pub(super) fn cases() -> [Case; 4] {
    [
        Case {
            name: "storage1023",
            limits: wgpu::Limits {
                max_compute_workgroup_storage_size: 1023,
                ..Default::default()
            },
            lanes: 1,
            recipe_count: 128,
        },
        Case {
            name: "storage1024",
            limits: wgpu::Limits {
                max_compute_workgroup_storage_size: 1024,
                ..Default::default()
            },
            lanes: 64,
            recipe_count: 128,
        },
        Case {
            name: "dispatch31",
            limits: wgpu::Limits {
                max_compute_workgroups_per_dimension: 31,
                ..Default::default()
            },
            lanes: 1,
            // Convert和prefilter mip0各六面由一个tile变为四个，增加36条recipe。
            recipe_count: 164,
        },
        Case {
            name: "dispatch32",
            limits: wgpu::Limits {
                max_compute_workgroups_per_dimension: 32,
                ..Default::default()
            },
            lanes: 64,
            recipe_count: 128,
        },
    ]
}

pub(super) fn mode(renderer: &WgpuCanvasRenderer, lanes: u32) {
    let current = renderer.scene.environment.stats();
    assert_eq!(current.cook_diffuse_lanes_per_output, Some(lanes));
    assert_eq!(current.cook_algorithm_revision, Some(2));
    assert_eq!(
        renderer
            .diagnostics()
            .environment
            .cook_diffuse_lanes_per_output,
        Some(lanes)
    );
}

/// 同一真实Device上的独立显式变体参考，不受进程模式选择干扰。
pub(super) fn forced(
    device: &wgpu::Device,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
    lanes: u32,
) -> WgpuCanvasRenderer {
    let mut renderer = WgpuCanvasRenderer::with_config(device, FORMAT, 1, config);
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
