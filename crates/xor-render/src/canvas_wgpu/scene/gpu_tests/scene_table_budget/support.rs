//! 实际descriptor、配对GPU观察owner与fresh生产图像，不额外虚构Buffer版本。
pub(super) use super::super::target_budget::support::{compare, encode, encode_requests, wait};
use super::*;
use crate::{
    canvas_scene::CanvasGizmoMode,
    canvas_wgpu::{
        resource_budget::{ResourceBudget, ResourceLease},
        scene::{bounds::SceneBounds, gpu_scene::GpuScenePlan, mesh::build_scene},
    },
    production::{CompiledMaterialLibrary, SceneTableBufferMemory},
};

pub(super) fn fixture(count: usize) -> CanvasSceneSnapshot {
    CanvasSceneSnapshot {
        objects: (0..count)
            .map(|i| {
                let mut object =
                    CanvasSceneObject::new(format!("scene-table-{i}"), CanvasSceneShape::Cube);
                object.position = if i == 0 {
                    [0.0; 3]
                } else {
                    [
                        (i % 17) as f32 * 0.12 - 0.96,
                        (i / 17 % 17) as f32 * 0.12 - 0.96,
                        0.0,
                    ]
                };
                object.scale = [if i == 0 { 0.5 } else { 0.055 }; 3];
                object.cast_shadows = false;
                object.material.inline_surface.unlit = true;
                object.material.inline_surface.base_color = [0.15, 0.65, 0.3, 1.0];
                object
            })
            .collect(),
        ..Default::default()
    }
}

pub(super) fn renderer(device: &wgpu::Device, count: usize, limit: u64) -> WgpuCanvasRenderer {
    let mut config = super::super::texture_uploads::config();
    config.gpu_visibility = true;
    config.gpu_spatial_visibility = true;
    config.scene_table_budget_bytes = limit;
    config.max_pending_upload_frames = 16;
    let mut renderer = WgpuCanvasRenderer::with_config(device, FORMAT, 1, config);
    assert!(renderer.diagnostics().capabilities.gpu_spatial_visibility);
    renderer.set_scene(&fixture(count));
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer
}

pub(super) fn planned_capacity(device: &wgpu::Device, count: usize) -> u64 {
    let probe = renderer(device, count, 1 << 30);
    let scene = fixture(count);
    let bounds = SceneBounds::build(&scene, &probe.scene.primitives, &Default::default()).unwrap();
    let mesh = build_scene(
        &scene,
        CanvasGizmoMode::Hidden,
        &probe.scene.primitives,
        &Default::default(),
        &CompiledMaterialLibrary::default(),
        true,
    );
    let plan = GpuScenePlan::plan_initial(&device.limits(), true, &scene, &mesh, &bounds).unwrap();
    plan.planned_capacities([
        112,
        16,
        16,
        32,
        std::mem::size_of::<crate::canvas_wgpu::scene::materials::MaterialParameters>() as u64,
    ])
    .into_iter()
    .sum::<u64>()
        + plan.planned_bounds_capacity(32).unwrap()
        // 原E73五槽采样真实208B owner也是同一场景表ledger；三代共享同采样键。
        + std::mem::size_of::<[u32; 72]>() as u64
}

pub(super) fn budget(renderer: &WgpuCanvasRenderer) -> ResourceBudget {
    renderer.scene.instance_buffers.resource_budget().clone()
}

pub(super) fn memory(renderer: &WgpuCanvasRenderer) -> SceneTableBufferMemory {
    renderer.scene.instance_buffers.memory(
        renderer
            .scene
            .materials
            .as_ref()
            .map_or(0, |m| m.named_capacity_bytes()),
        renderer
            .scene
            .materials
            .as_ref()
            .map_or(0, |c| c.uniform_capacity_bytes()),
        renderer
            .scene
            .materials
            .as_ref()
            .map_or(0, |c| c.sampling_capacity_bytes()),
    )
}

pub(super) fn owners(renderer: &WgpuCanvasRenderer) -> Vec<(wgpu::Buffer, ResourceLease)> {
    let instances = &renderer.scene.instance_buffers;
    let mut result: Vec<_> = instances
        .storage_buffers()
        .unwrap()
        .into_iter()
        .zip(instances.storage_leases().unwrap())
        .map(|(b, l)| (b.clone(), l.clone()))
        .collect();
    result.push((
        instances.material_buffer().unwrap().clone(),
        instances.material_lease().unwrap().clone(),
    ));
    result.push((
        instances.bounds_buffer().unwrap().clone(),
        instances.bounds_lease().unwrap().clone(),
    ));
    result
}

pub(super) fn settle(renderer: &mut WgpuCanvasRenderer, device: &wgpu::Device) {
    drop(renderer.upload_pool.begin(device).unwrap());
}

pub(super) fn fresh(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    scene: &CanvasSceneSnapshot,
) -> super::super::target_budget::support::Capture {
    let mut fresh = renderer(device, 0, 1 << 30);
    fresh.set_scene(scene);
    encode(&mut fresh, device, queue, [64, 64])
        .unwrap()
        .submit(device, queue)
}
