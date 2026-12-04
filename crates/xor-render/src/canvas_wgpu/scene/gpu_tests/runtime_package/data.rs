//! 作者五槽小mip、真实子槽/继承和合法LOD链；只从公开源快照构造。
use super::*;
use crate::canvas_scene::{
    CanvasLayerMask, CanvasLightKind, CanvasProjection, CanvasSceneCamera, CanvasSceneLight,
    EnvironmentMode,
};

pub(super) fn input() -> (
    CanvasSceneSnapshot,
    RenderAssetSnapshot,
    RuntimeRenderOptions,
) {
    let vertices: Arc<[RenderMeshVertex]> = [
        ([-1.0, -1.0, 0.0], [-0.0, 0.0]),
        ([1.0, -1.0, 0.0], [1.0, 0.0]),
        ([-1.0, 1.0, 0.0], [0.0, 1.0]),
        ([1.0, 1.0, 0.0], [1.0, 1.0]),
    ]
    .into_iter()
    .map(|(position, uv)| RenderMeshVertex {
        position,
        normal: [0.0, 0.0, 1.0],
        uv,
        tangent: [1.0, 0.0, 0.0, 1.0],
    })
    .collect::<Vec<_>>()
    .into();
    let fine = RenderMeshAsset {
        animation: None,
        uv1: None,
        key: "package-fine".into(),
        revision: 41,
        vertices,
        indices: Arc::from([0, 1, 2, 2, 1, 3]),
        submeshes: vec![
            RenderSubmesh {
                primitive: Default::default(),
                volume_transform: None,
                uv1_available: false,
                tangent_tex_coord: 0,
                edge_indices: None,
                index_start: 0,
                index_count: 3,
                material_slot: 0,
                default_material: Some("package-mask".into()),
            },
            RenderSubmesh {
                primitive: Default::default(),
                volume_transform: None,
                uv1_available: false,
                tangent_tex_coord: 0,
                edge_indices: Some(Arc::from([])),
                index_start: 3,
                index_count: 3,
                material_slot: 7,
                default_material: Some("package-opaque".into()),
            },
        ],
    };
    // 不同作者key共享CPU banks；GPU仅按原key/revision去重，不偷换为bank identity。
    let mut coarse = fine.clone();
    coarse.key = "package-coarse".into();
    coarse.revision = 52;
    let textures: Vec<_> = [[9, 5], [5, 3], [17, 1], [3, 1], [5, 9]]
        .into_iter()
        .enumerate()
        .map(|(slot, extent)| texture(slot, extent))
        .collect();
    let slots = RenderMaterialTextures {
        anisotropy: None,
        sheen: None,
        transmission: None,
        volume: None,
        specular: None,

        coordinates: Default::default(),
        samplers: Default::default(),
        base_color: Some(textures[0].key.clone()),
        normal: Some(textures[1].key.clone()),
        metallic_roughness: Some(textures[2].key.clone()),
        occlusion: Some(textures[3].key.clone()),
        emissive: Some(textures[4].key.clone()),
        clearcoat: None,
    };
    let material = RenderMaterialAsset {
        named_parameters: Default::default(),
        program: None,
        key: "package-mask".into(),
        revision: 63,
        label: "包Mask父材质".into(),
        textures: slots,
        surface: RenderMaterialSurface {
            base_color: [0.75, 0.6, 0.85, 1.0],
            roughness: 0.65,
            metallic: 0.3,
            emissive_color: [0.3, 0.2, 0.4],
            emissive_strength: 0.5,
            normal_scale: 0.8,
            occlusion_strength: 0.7,
            double_sided: true,
            alpha_mode: RenderAlphaMode::Mask,
            alpha_cutoff: 0.5,
            ..Default::default()
        },
    };
    let instance = RenderMaterialInstanceAsset {
        key: "package-opaque".into(),
        revision: 74,
        label: "包继承Opaque".into(),
        parent: material.key.clone(),
        overrides: RenderMaterialOverrides {
            base_color: Some([0.35, 0.7, 0.55, 1.0]),
            roughness: Some(0.45),
            alpha_mode: Some(RenderAlphaMode::Opaque),
            ..Default::default()
        },
    };
    let assets = RenderAssetSnapshot {
        textures,
        meshes: vec![fine, coarse],
        materials: vec![material],
        material_instances: vec![instance],
        mesh_lods: vec![RenderMeshLodChain {
            base_mesh_key: "package-fine".into(),
            base_revision: 41,
            revision: 85,
            levels: vec![RenderMeshLodLevel {
                mesh_key: "package-coarse".into(),
                revision: 52,
                geometric_error_local: 0.001,
            }],
        }],
        ..Default::default()
    };
    let mut scene = CanvasSceneSnapshot::default();
    scene.environment.mode = EnvironmentMode::Disabled;
    scene.camera = Some(CanvasSceneCamera {
        cull_mask: CanvasLayerMask::ALL,
        position: [0.0, 0.0, 4.0],
        rotation_degrees: [0.0; 3],
        target: Some([0.0; 3]),
        up: Some([0.0, 1.0, 0.0]),
        projection: CanvasProjection::Perspective {
            vertical_fov_degrees: 60.0,
            near: 0.1,
            far: 100.0,
        },
    });
    for (id, key, position) in [
        ("fine-a", "package-fine", [-0.65, 0.45, 0.0]),
        ("fine-b", "package-fine", [0.65, 0.45, 0.0]),
        ("coarse-a", "package-coarse", [0.0, -0.65, -0.15]),
    ] {
        let mut object = CanvasSceneObject::new(id, CanvasSceneShape::Plane);
        object.mesh_asset = Some(key.into());
        object.position = position;
        object.scale = [0.4; 3];
        scene.objects.push(object);
    }
    let mut sun = CanvasSceneLight::new("package-sun", CanvasLightKind::Directional);
    sun.direction = [0.0, 0.0, -1.0];
    sun.intensity = 1200.0;
    scene.lights.push(sun);
    let options = RuntimeRenderOptions::new(ProductionRendererConfig {
        gpu_visibility: true,
        gpu_mesh_lod: true,
        gpu_multi_draw: true,
        gpu_local_lights: false,
        gpu_environment_ibl: false,
        gpu_occlusion_producer: false,
        default_directional_light_when_empty: false,
        mesh_lod_screen_error_pixels: 0.5,
        geometry_page_bytes: 4096,
        material_texture_residency: MaterialTextureResidencyPolicy::MaxDimension(4),
        shadow_quality: ShadowQuality::Low,
        exposure_ev: 0.25,
        tonemap: TonemapOperator::Reinhard,
        bloom: BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    })
    .unwrap();
    (scene, assets, options)
}

fn texture(slot: usize, extent: [u32; 2]) -> RenderTextureAsset {
    let mips = (0..u32::BITS - extent[0].max(extent[1]).leading_zeros())
        .map(|level| {
            let [width, height] = extent.map(|dimension| (dimension >> level).max(1));
            let mut bytes = Vec::new();
            for y in 0..height {
                for x in 0..width {
                    let q = ((x * 13 + y * 17 + level * 19) % 47) as u8;
                    bytes.extend_from_slice(&match slot {
                        0 => [
                            80 + q,
                            140 - q / 2,
                            70 + q / 3,
                            if (x + y) % 2 == 0 { 255 } else { 40 },
                        ],
                        1 => [125 + q / 4, 130 + q / 3, 225 + q / 2, 255],
                        2 => [255, 110 + q, 70 + q / 2, 255],
                        3 => [160 + q, 255, 255, 255],
                        _ => [30 + q / 2, 20 + q / 3, 40 + q / 4, 255],
                    });
                }
            }
            RenderTextureMip {
                width,
                height,
                rgba8: bytes.into(),
            }
        })
        .collect();
    RenderTextureAsset {
        cooked_bc7: None,
        mip_provenance: None,
        key: format!("package-slot-{slot}"),
        revision: 90 + slot as u64,
        srgb: slot == 0 || slot == 4,
        mips,
    }
}
