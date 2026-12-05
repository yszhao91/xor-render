//! 作者表面只由材质决定；同步平移相机与水平表面不能混入世界坐标工具网格。
use super::*;
use crate::{
    canvas::RenderViewCamera,
    canvas_scene::{
        CanvasGizmoMode, CanvasLayerMask, CanvasProjection, CanvasSceneCamera, EnvironmentMode,
    },
    production::{
        RenderAlphaMode, RenderAssetSnapshot, RenderMaterialAsset, RenderMaterialSurface,
        RenderMaterialTextures, RenderTextureAsset, RenderTextureMip,
    },
};
use std::sync::Arc;
use xor_gpu::{GpuContext, GpuInstance};

mod occlusion;

const EXTENT: [u32; 2] = [64, 64];

/// 新合同独立配置，避免扩大其他专项私有夹具的可见性。
fn configuration() -> ProductionRendererConfig {
    ProductionRendererConfig {
        gpu_visibility: false,
        gpu_local_lights: false,
        gpu_environment_ibl: false,
        shadow_quality: ShadowQuality::Disabled,
        default_directional_light_when_empty: false,
        target_budget_bytes: 64 << 20,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    }
}

fn context(attributes: bool) -> Arc<GpuContext> {
    let backend = match std::env::var("XOR_RENDER_TEST_BACKEND").as_deref() {
        Ok("vulkan") => wgpu::Backends::VULKAN,
        Ok("dx12") => wgpu::Backends::DX12,
        _ => wgpu::Backends::PRIMARY,
    };
    let instance = GpuInstance::new(wgpu::InstanceDescriptor {
        backends: backend,
        flags: wgpu::InstanceFlags::default(),
        memory_budget_thresholds: Default::default(),
        backend_options: Default::default(),
        display: None,
    });
    let result = pollster::block_on(GpuContext::request_owned(
        instance,
        &wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        },
        |_| wgpu::DeviceDescriptor {
            required_limits: wgpu::Limits {
                max_storage_buffers_per_shader_stage: if attributes { 0 } else { 8 },
                ..Default::default()
            },
            ..Default::default()
        },
    ))
    .expect("表面纯净合同需要真实GPU，不能把设备缺失当通过");
    assert_ne!(
        result.adapter().get_info().device_type,
        wgpu::DeviceType::Cpu
    );
    eprintln!(
        "表面纯净 actual attributes={attributes} adapter={:?} features={:?} limits={:?}",
        result.adapter().get_info(),
        result.device().features(),
        result.device().limits()
    );
    result
}

fn texture(key: &str, srgb: bool, pixel: [u8; 4], mask: bool) -> RenderTextureAsset {
    let rgba8 = (0..4)
        .flat_map(|i| {
            let mut value = pixel;
            if mask {
                value[3] = if i % 2 == 0 { 0 } else { 255 };
            }
            value
        })
        .collect::<Vec<_>>();
    RenderTextureAsset {
        key: key.into(),
        revision: 1,
        srgb,
        cooked_bc7: None,
        mip_provenance: None,
        mips: vec![
            RenderTextureMip {
                width: 2,
                height: 2,
                rgba8: rgba8.into(),
            },
            RenderTextureMip {
                width: 1,
                height: 1,
                rgba8: pixel.into(),
            },
        ],
    }
}

fn assets(textured: bool, masked: bool) -> RenderAssetSnapshot {
    let textures = if textured {
        RenderMaterialTextures {
            anisotropy: None,
            sheen: None,
            transmission: None,
            volume: None,
            specular: None,

            coordinates: Default::default(),
            samplers: Default::default(),
            base_color: Some("purity-base".into()),
            normal: Some("purity-normal".into()),
            metallic_roughness: Some("purity-mr".into()),
            occlusion: Some("purity-ao".into()),
            emissive: Some("purity-emissive".into()),
            clearcoat: None,
        }
    } else {
        Default::default()
    };
    RenderAssetSnapshot {
        materials: vec![RenderMaterialAsset {
            named_parameters: Default::default(),
            program: None,
            key: "purity-material".into(),
            label: "纯作者表面".into(),
            revision: 1,
            surface: RenderMaterialSurface {
                base_color: [0.35, 0.2, 0.08, 1.0],
                emissive_color: [0.11, 0.07, 0.03],
                emissive_strength: 0.3,
                unlit: true,
                alpha_mode: if masked {
                    RenderAlphaMode::Mask
                } else {
                    RenderAlphaMode::Opaque
                },
                ..Default::default()
            },
            textures,
        }],
        textures: if textured {
            vec![
                texture("purity-base", true, [180, 120, 70, 255], masked),
                // 接近切线+Z，实际表面仍近乎水平，旧normal.y网格资格成立。
                texture("purity-normal", false, [128, 128, 255, 255], false),
                texture("purity-mr", false, [0, 170, 80, 255], false),
                texture("purity-ao", false, [160, 0, 0, 255], false),
                texture("purity-emissive", true, [80, 50, 25, 255], false),
            ]
        } else {
            Vec::new()
        },
        ..Default::default()
    }
}

fn scene(height: f32) -> CanvasSceneSnapshot {
    let mut object = CanvasSceneObject::new("author-plane", CanvasSceneShape::Plane);
    object.position = [0.0, height, 0.0];
    object.scale = [2.0, 1.0, 2.0];
    object.cast_shadows = false;
    object.material.slots = vec!["purity-material".into()];
    let mut result = CanvasSceneSnapshot {
        objects: vec![object],
        camera: Some(CanvasSceneCamera {
            cull_mask: CanvasLayerMask::ALL,
            position: [0.0, height + 4.0, 0.0],
            target: Some([0.0, height, 0.0]),
            up: Some([0.0, 0.0, -1.0]),
            rotation_degrees: [0.0; 3],
            projection: CanvasProjection::Orthographic {
                vertical_size: 2.0,
                near: 0.1,
                far: 10.0,
            },
        }),
        ..Default::default()
    };
    result.environment.mode = EnvironmentMode::Disabled;
    result
}

fn draw(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    label: &str,
    attributes: bool,
) -> scene_msaa::fixture::Capture {
    let config = configuration();
    let mut renderer = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    assert_eq!(renderer.scene.pipelines.storage_instances, !attributes);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    let request = RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        id: "surface-purity".into(),
        rect: PhysicalCanvasRect::new(0, 0, EXTENT[0], EXTENT[1]),
        profile: RenderCanvasProfile::Game,
        view_camera: Some(RenderViewCamera {
            visibility_distance: Default::default(),
            camera: scene.camera.unwrap(),
            cut_revision: 0,
        }),
        clear_color: [0.0, 0.0, 0.0, 1.0],
    };
    // 复用已有主图与实际HDR textureLoad回读，不替换生产材质Shader/Buffer权限。
    let capture =
        scene_msaa::fixture::encode(&mut renderer, context, EXTENT, &[request], 1, true, true)
            .unwrap()
            .submit(context);
    // Plane仍是6索引/2三角形；全帧work还包含天空和Tonemap各一个全屏三角形。
    assert_eq!(renderer.diagnostics().work.indexed_draw_calls, 1);
    assert_eq!(renderer.diagnostics().work.submitted_triangles, 4);
    let record = serde_json::json!({
        "schema":"XOR_PBR_SURFACE_PURITY_V1",
        "attributes":attributes,"scene":scene,
        "materials":assets.materials.iter().map(|m|serde_json::json!({
            "key":m.key,"surface":m.surface,"textures":m.textures,
        })).collect::<Vec<_>>(),
        "texture_slots":assets.textures.iter().map(|t|(&t.key,t.srgb)).collect::<Vec<_>>(),
        "diagnostics":renderer.diagnostics(),
        "scope":"作者表面世界平移不变；unlit隔离照明；非完整PBR质量/性能验收",
    });
    image::save(label, "json", &serde_json::to_vec_pretty(&record).unwrap());
    capture
}

#[test]
#[ignore = "真实GPU：Storage/Attributes命名五槽水平表面同步平移，RGBA/HDR严格不变"]
fn production_author_surfaces_are_invariant_under_world_translation() {
    for attributes in [false, true] {
        let context = context(attributes);
        let mut opaque: Option<scene_msaa::fixture::Capture> = None;
        for (name, textured, masked) in [
            ("plain", false, false),
            ("five-slots", true, false),
            ("five-slots-mask", true, true),
        ] {
            let label = format!("pbr-purity-attributes{attributes}-{name}");
            let assets = assets(textured, masked);
            let actual = draw(
                &context,
                &scene(0.0),
                &assets,
                &format!("{label}-actual"),
                attributes,
            );
            let reference = draw(
                &context,
                &scene(2.0),
                &assets,
                &format!("{label}-reference"),
                attributes,
            );
            assert_eq!(actual.output.len(), 64 * 64 * 4);
            assert_eq!(actual.hdr.len(), 64 * 64 * 8);
            data_layers::fixture::equal(&label, &actual, &reference);
            // 整个Plane覆盖画面；无贴图必须保持单一作者颜色，不能两张空图相等。
            if !textured {
                assert!(actual.output[..3].iter().any(|v| *v > 0));
                assert!(actual
                    .output
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .all(|p| p == &actual.output[..4]));
            }
            if masked {
                assert_ne!(
                    actual.output,
                    opaque.as_ref().unwrap().output,
                    "实际Mask必须改变覆盖"
                );
            } else if textured {
                opaque = Some(actual);
            }
        }
    }
    occlusion::contract();
}
