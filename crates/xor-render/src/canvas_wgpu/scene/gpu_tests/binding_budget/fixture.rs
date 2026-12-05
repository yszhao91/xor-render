//! 同一生产配置与实际账本；不使用CPU模拟替代属性或Storage路径。
use super::*;

pub(super) fn scene(count: usize) -> CanvasSceneSnapshot {
    CanvasSceneSnapshot {
        objects: (0..count)
            .map(|i| {
                let mut object =
                    CanvasSceneObject::new(format!("binding-{i}"), CanvasSceneShape::Cube);
                object.position = [(i % 8) as f32 * 0.21 - 0.315, (i / 8) as f32 * 0.21, 0.0];
                object.scale = [0.18; 3];
                object.cast_shadows = true;
                object.material.inline_surface.unlit = true;
                object.material.inline_surface.base_color =
                    [0.2 + i as f32 * 0.01, 0.55, 0.25, 1.0];
                object.material.inline_surface.roughness = 0.2 + i as f32 * 0.01;
                object
            })
            .collect(),
        environment: CanvasSceneEnvironment {
            mode: EnvironmentMode::Disabled,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// 即使实际绑定key未改变，权威资产修订也必须覆盖force重建准入。
pub(super) fn assets(revision: u64) -> RenderAssetSnapshot {
    RenderAssetSnapshot {
        materials: vec![RenderMaterialAsset {
            named_parameters: Default::default(),
            program: None,
            key: "unused-force-revision".into(),
            revision,
            label: "全批材质重建修订标记".into(),
            surface: Default::default(),
            textures: Default::default(),
        }],
        ..Default::default()
    }
}

pub(super) fn config(limit: u64, producer: bool) -> ProductionRendererConfig {
    let mut config = ProductionRendererConfig {
        gpu_visibility: false,
        gpu_local_lights: false,
        gpu_environment_ibl: false,
        gpu_occlusion_producer: producer,
        shadow_quality: if producer {
            ShadowQuality::Low
        } else {
            ShadowQuality::Disabled
        },
        default_directional_light_when_empty: producer,
        scene_table_budget_bytes: limit,
        max_pending_upload_frames: 16,
        ..Default::default()
    };
    config.bloom.enabled = false;
    config
}

pub(super) fn renderer(
    device: &wgpu::Device,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
) -> WgpuCanvasRenderer {
    let mut renderer = WgpuCanvasRenderer::with_config(device, FORMAT, 1, config);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    renderer
}

pub(super) fn draw(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> frame::Capture {
    frame::encode(renderer, device, queue, [64, 64])
        .unwrap()
        .submit(device, queue)
}

pub(super) fn fresh(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
) -> frame::Capture {
    draw(&mut renderer(device, scene, assets, config), device, queue)
}

pub(super) fn settle(renderer: &mut WgpuCanvasRenderer, device: &wgpu::Device) {
    drop(renderer.upload_pool.begin(device).unwrap());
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

pub(super) fn uniform_owners(renderer: &WgpuCanvasRenderer) -> Vec<(wgpu::Buffer, ResourceLease)> {
    let mut owners = renderer
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_uniform_owners();
    owners.sort_by_key(|(_, lease)| lease.id());
    for (buffer, lease) in &owners {
        assert_eq!(buffer.size(), lease.bytes());
        assert_eq!(buffer.size(), 64);
    }
    owners
}

pub(super) fn table_owners(renderer: &WgpuCanvasRenderer) -> Vec<(wgpu::Buffer, ResourceLease)> {
    let tables = &renderer.scene.instance_buffers;
    let mut owners: Vec<_> = tables
        .storage_buffers()
        .unwrap()
        .into_iter()
        .zip(tables.storage_leases().unwrap())
        .map(|(b, l)| (b.clone(), l.clone()))
        .collect();
    owners.push((
        tables.material_buffer().unwrap().clone(),
        tables.material_lease().unwrap().clone(),
    ));
    for (buffer, lease) in &owners {
        assert_eq!(buffer.size(), lease.bytes());
    }
    owners
}
