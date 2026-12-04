//! 公开Canvas入口、实际descriptor与fresh图像；不替换内部资源或虚构创建计数。
pub(super) use super::super::target_budget::support::{
    compare, encode, encode_requests, request, wait,
};
use super::*;
use crate::canvas_wgpu::scene::{bounds::SceneBounds, mesh::build_scene};
use crate::production::{CompiledMaterialLibrary, VisibilityBufferMemory};

pub(super) fn fixture(count: usize) -> CanvasSceneSnapshot {
    CanvasSceneSnapshot {
        objects: (0..count)
            .map(|i| {
                let mut object =
                    CanvasSceneObject::new(format!("budget-{i}"), CanvasSceneShape::Cube);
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
    config.visibility_budget_bytes = limit;
    config.max_pending_upload_frames = 16;
    let mut renderer = WgpuCanvasRenderer::with_config(device, FORMAT, 1, config);
    assert!(renderer.diagnostics().capabilities.gpu_spatial_visibility);
    renderer.set_scene(&fixture(count));
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer
}

pub(super) fn planned_capacity(device: &wgpu::Device, count: usize) -> u64 {
    let probe = renderer(device, count, 1 << 30);
    let snapshot = fixture(count);
    let bounds =
        SceneBounds::build(&snapshot, &probe.scene.primitives, &Default::default()).unwrap();
    let mesh = build_scene(
        &snapshot,
        crate::canvas_scene::CanvasGizmoMode::Hidden,
        &probe.scene.primitives,
        &Default::default(),
        &CompiledMaterialLibrary::default(),
        true,
    );
    probe
        .scene
        .visibility
        .as_ref()
        .unwrap()
        .plan_mesh(&device.limits(), &mesh, &bounds)
        .unwrap()
        .capacity_bytes
}

pub(super) fn settle(renderer: &mut WgpuCanvasRenderer, device: &wgpu::Device) {
    drop(renderer.upload_pool.begin(device).unwrap());
}

pub(super) fn memory(renderer: &WgpuCanvasRenderer) -> VisibilityBufferMemory {
    let memory = renderer.scene.visibility_memory();
    assert!(memory.recorded);
    assert_eq!(
        memory.current_capacity_bytes,
        [
            memory.params_capacity_bytes,
            memory.scratch_capacity_bytes,
            memory.scan_stages_capacity_bytes,
            memory.catalog_capacity_bytes,
            memory.visible_capacity_bytes,
            memory.indirect_capacity_bytes,
            memory.bases_capacity_bytes,
            memory.hierarchy_capacity_bytes,
        ]
        .into_iter()
        .sum::<u64>()
    );
    memory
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

pub(super) fn budget(
    renderer: &WgpuCanvasRenderer,
) -> crate::canvas_wgpu::resource_budget::ResourceBudget {
    renderer.scene.visibility.as_ref().unwrap().test_budget()
}

pub(super) fn identities(renderer: &WgpuCanvasRenderer) -> Vec<[u32; 4]> {
    let crate::canvas_wgpu::scene::instance_buffers::InstanceBuffers::SceneTables(tables) =
        &renderer.scene.instance_buffers
    else {
        panic!("Visibility必须具备GPU Scene")
    };
    (0..renderer.scene.mesh.instances.len())
        .map(|draw| tables.test_reference(draw))
        .collect()
}
