//! 具有Mask孔洞、法线贴图、粗糙度贴图和更前Blend的独立平面参考。
use super::*;
use crate::production::{
    RenderMeshAsset, RenderMeshLodChain, RenderMeshLodLevel, RenderMeshVertex, RenderSubmesh,
    RenderTextureAsset, RenderTextureMip,
};

pub(in crate::canvas_wgpu::scene::gpu_tests) fn context(
    attributes: bool,
) -> Arc<xor_gpu::GpuContext> {
    context_with_sampled_limit(attributes, 29)
}

/// acquired limit是真设备请求；完整族和弱设备拒绝在同一factory验证。
pub(in crate::canvas_wgpu::scene::gpu_tests) fn context_with_sampled_limit(
    attributes: bool,
    sampled: u32,
) -> Arc<xor_gpu::GpuContext> {
    let backend = match std::env::var("XOR_RENDER_TEST_BACKEND").as_deref() {
        Ok("vulkan") => wgpu::Backends::VULKAN,
        Ok("dx12") => wgpu::Backends::DX12,
        _ => wgpu::Backends::PRIMARY,
    };
    let instance = xor_gpu::GpuInstance::new(wgpu::InstanceDescriptor {
        backends: backend,
        flags: wgpu::InstanceFlags::default(),
        memory_budget_thresholds: wgpu::MemoryBudgetThresholds::default(),
        backend_options: wgpu::BackendOptions::default(),
        display: None,
    });
    let context = pollster::block_on(xor_gpu::GpuContext::request_owned(
        instance,
        &wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        },
        |adapter| {
            let features = if attributes {
                wgpu::Features::empty()
            } else {
                wgpu::Features::MULTI_DRAW_INDIRECT_COUNT | wgpu::Features::INDIRECT_FIRST_INSTANCE
            };
            assert!(adapter.features().contains(features));
            wgpu::DeviceDescriptor {
                required_features: features,
                required_limits: wgpu::Limits {
                    max_sampled_textures_per_shader_stage: sampled
                        .min(adapter.limits().max_sampled_textures_per_shader_stage),
                    max_storage_buffers_per_shader_stage: if attributes { 0 } else { 8 },
                    max_samplers_per_shader_stage: adapter
                        .limits()
                        .max_samplers_per_shader_stage
                        .min(18),
                    max_uniform_buffers_per_shader_stage: adapter
                        .limits()
                        .max_uniform_buffers_per_shader_stage
                        .min(12),
                    max_dynamic_uniform_buffers_per_pipeline_layout: adapter
                        .limits()
                        .max_dynamic_uniform_buffers_per_pipeline_layout
                        .min(5),
                    ..Default::default()
                },
                ..Default::default()
            }
        },
    ))
    .unwrap();
    eprintln!(
        "E65 actual GPU: {:?}; features={:?}; attributes={attributes}",
        context.adapter().get_info(),
        context.device().features()
    );
    context
}

fn mesh(key: &str) -> RenderMeshAsset {
    RenderMeshAsset {
        animation: None,
        key: key.into(),
        revision: 1,
        uv1: None,
        vertices: [
            [-1.0, -1.0, 0.0],
            [1.0, -1.0, 0.0],
            [1.0, 1.0, 0.0],
            [-1.0, 1.0, 0.0],
        ]
        .into_iter()
        .zip([[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]])
        .map(|(position, uv)| RenderMeshVertex {
            position,
            uv,
            normal: [0.0, 0.0, 1.0],
            tangent: [1.0, 0.0, 0.0, 1.0],
        })
        .collect::<Vec<_>>()
        .into(),
        indices: vec![0, 1, 2, 0, 2, 3].into(),
        submeshes: vec![RenderSubmesh {
            primitive: Default::default(),
            volume_transform: None,
            uv1_available: false,
            tangent_tex_coord: 0,
            edge_indices: None,
            index_start: 0,
            index_count: 6,
            material_slot: 0,
            default_material: None,
        }],
    }
}
fn texture(key: &str, srgb: bool, width: u32, bytes: Vec<u8>) -> RenderTextureAsset {
    RenderTextureAsset {
        key: key.into(),
        revision: 1,
        srgb,
        cooked_bc7: None,
        mip_provenance: None,
        mips: vec![RenderTextureMip {
            width,
            height: 1,
            rgba8: bytes.into(),
        }],
    }
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn scene_assets(
) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let camera = CanvasSceneCamera {
        position: [0.0, 0.0, 3.0],
        target: Some([0.0; 3]),
        up: Some([0.0, 1.0, 0.0]),
        projection: CanvasProjection::Orthographic {
            vertical_size: 2.8,
            near: 0.1,
            far: 10.0,
        },
        rotation_degrees: [0.0; 3],
        cull_mask: crate::canvas_scene::CanvasLayerMask::default_camera(),
    };
    let mut scene = CanvasSceneSnapshot {
        camera: Some(camera),
        ..Default::default()
    };
    for (id, z, alpha) in [
        ("front-original", 0.0, RenderAlphaMode::Mask),
        ("back-original", -1.0, RenderAlphaMode::Opaque),
        ("blend-excluded", 0.5, RenderAlphaMode::Blend),
    ] {
        let mut object = CanvasSceneObject::new(id, CanvasSceneShape::Plane);
        object.mesh_asset = Some("fine".into());
        object.position[2] = z;
        object.cast_shadows = false;
        object.material.inline_surface.alpha_mode = alpha;
        object.material.inline_surface.base_color = [
            0.3,
            0.5,
            0.8,
            if alpha == RenderAlphaMode::Blend {
                0.5
            } else {
                1.0
            },
        ];
        object.material.inline_surface.roughness = if alpha == RenderAlphaMode::Mask {
            0.6
        } else {
            0.8
        };
        object.material.inline_surface.emissive_color = [0.3, 0.5, 0.8];
        object.material.inline_surface.emissive_strength = 1.0;
        if alpha == RenderAlphaMode::Mask {
            object.material.inline_textures.base_color = Some("mask".into());
            object.material.inline_textures.normal = Some("normal".into());
            object.material.inline_textures.metallic_roughness = Some("mr".into());
        }
        scene.objects.push(object);
    }
    // 同绑定、不同几何地址的连续批次，令真实Count兼容段有至少两个bin。
    // 第二平面在back之后，同一pixel最近对象仍由独立depth oracle决定。
    let mut sibling = scene.objects[1].clone();
    sibling.id = "back-secondary".into();
    sibling.mesh_asset = Some("sibling".into());
    sibling.position[2] = -1.5;
    scene.objects.insert(2, sibling);
    let assets = RenderAssetSnapshot {
        meshes: vec![mesh("fine"), mesh("coarse"), mesh("sibling")],
        textures: vec![
            texture("mask", true, 2, vec![255, 255, 255, 0, 255, 255, 255, 255]),
            texture("normal", false, 1, vec![210, 160, 235, 255]),
            texture("mr", false, 1, vec![255, 128, 0, 255]),
        ],
        mesh_lods: vec![RenderMeshLodChain {
            base_mesh_key: "fine".into(),
            base_revision: 1,
            revision: 1,
            levels: vec![RenderMeshLodLevel {
                mesh_key: "coarse".into(),
                revision: 1,
                geometric_error_local: 0.01,
            }],
        }],
        ..Default::default()
    };
    (scene, assets)
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn requests(
    mask: CanvasAuxiliaryOutputs,
) -> Vec<RenderCanvasRequest> {
    [RenderCanvasProfile::Game, RenderCanvasProfile::Cad]
        .into_iter()
        .enumerate()
        .map(|(index, profile)| RenderCanvasRequest {
            auxiliary_outputs: mask,
            view_camera: None,
            id: format!("shared-{index}"),
            rect: PhysicalCanvasRect::new(index as u32 * 48, 0, 48, 48),
            profile,
            clear_color: [0.0, 0.0, 0.0, 1.0],
        })
        .collect()
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn renderer(
    context: &Arc<xor_gpu::GpuContext>,
    samples: SceneMsaaMode,
    route: u32,
) -> WgpuCanvasRenderer {
    let config = ProductionRendererConfig {
        scene_msaa: samples,
        gpu_visibility: route > 0,
        gpu_spatial_visibility: route == 2,
        gpu_mesh_lod: route == 3,
        gpu_multi_draw: route >= 2,
        gpu_environment_ibl: false,
        gpu_local_lights: false,
        shadow_quality: ShadowQuality::Disabled,
        default_directional_light_when_empty: false,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut renderer = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
    let (scene, assets) = scene_assets();
    renderer.set_assets(&assets);
    renderer.set_scene(&scene);
    renderer
}
