//! 极小公开Canvas入口；只使用真实生产LOD与描述容量，不注入替代GPU资源。
pub(super) use super::super::target_budget::support::encode;
use super::super::*;
use crate::{
    canvas_scene::{CanvasGizmoMode, EnvironmentMode},
    production::MeshLodBufferMemory,
};

pub(super) fn fixture(count: usize) -> CanvasSceneSnapshot {
    let mut scene = CanvasSceneSnapshot::default();
    scene.environment.mode = EnvironmentMode::Disabled;
    scene.objects = (0..count)
        .map(|index| {
            let mut object =
                CanvasSceneObject::new(format!("lod-budget-{index}"), CanvasSceneShape::Cube);
            object.position = [
                (index % 17) as f32 * 0.06 - 0.48,
                (index / 17 % 17) as f32 * 0.06 - 0.48,
                0.0,
            ];
            object.scale = [if index == 0 { 0.25 } else { 0.035 }; 3];
            object.cast_shadows = false;
            object.material.inline_surface.emissive_color = [0.2, 0.5, 0.3];
            object.material.inline_surface.emissive_strength = 1.0;
            object
        })
        .collect();
    scene
}

pub(super) fn renderer(device: &wgpu::Device, count: usize, limit: u64) -> WgpuCanvasRenderer {
    let config = ProductionRendererConfig {
        gpu_mesh_lod: true,
        gpu_visibility: true,
        mesh_lod_budget_bytes: limit,
        max_pending_upload_frames: 16,
        shadow_quality: ShadowQuality::Disabled,
        default_directional_light_when_empty: false,
        ..Default::default()
    };
    let mut renderer = WgpuCanvasRenderer::with_config(device, FORMAT, 1, config);
    renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_scene(&fixture(count));
    renderer
}

pub(super) fn settle(renderer: &mut WgpuCanvasRenderer, device: &wgpu::Device) {
    drop(renderer.upload_pool.begin(device).unwrap());
}

pub(super) fn memory(renderer: &WgpuCanvasRenderer) -> MeshLodBufferMemory {
    let memory = renderer.scene.mesh_lod_memory();
    assert!(memory.recorded);
    let lod = renderer
        .scene
        .lod
        .as_ref()
        .expect("必须运行真实GPU LOD生产链");
    assert_eq!(
        memory.current_capacity_bytes,
        lod.actual_buffer_sizes().into_iter().sum::<u64>()
    );
    assert!(memory.bases_capacity_bytes > 0);
    assert!(
        renderer.scene.visibility.is_none(),
        "LOD与旧visibility不借两个ledger分享一个quota"
    );
    memory
}

pub(super) fn capacity(device: &wgpu::Device, queue: &wgpu::Queue, count: usize) -> u64 {
    let mut probe = renderer(device, count, 1 << 30);
    encode(&mut probe, device, queue, [64, 64])
        .unwrap()
        .submit(device, queue);
    settle(&mut probe, device);
    memory(&probe).current_capacity_bytes
}
