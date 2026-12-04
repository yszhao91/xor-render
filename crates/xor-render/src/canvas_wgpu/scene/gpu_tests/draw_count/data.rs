//! 独立作者三角与共享coarse：长run跨页、alias、非零source和Mask/Blend分界。
use super::*;
use crate::canvas_scene::{
    CanvasLayerMask, CanvasProjection, CanvasSceneCamera, CanvasShadowCasterPolicy, EnvironmentMode,
};
use crate::production::{
    RenderAlphaMode, RenderMeshAsset, RenderMeshLodChain, RenderMeshLodLevel, RenderMeshVertex,
    RenderSubmesh,
};

fn triangle(key: &str) -> RenderMeshAsset {
    let vertices =
        [[-0.4, -0.4, 0.0], [0.4, -0.4, 0.0], [0.0, 0.4, 0.0]].map(|position| RenderMeshVertex {
            position,
            normal: [0.0, 0.0, 1.0],
            uv: [position[0] + 0.5, position[1] + 0.5],
            tangent: [1.0, 0.0, 0.0, 1.0],
        });
    RenderMeshAsset {
        animation: None,
        uv1: None,
        key: key.into(),
        revision: 1,
        vertices: vertices.into(),
        indices: vec![0, 1, 2].into(),
        submeshes: vec![RenderSubmesh {
            primitive: Default::default(),
            volume_transform: None,
            uv1_available: false,
            tangent_tex_coord: 0,
            index_start: 0,
            index_count: 3,
            material_slot: 0,
            default_material: None,
            edge_indices: None,
        }],
    }
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn scene() -> (CanvasSceneSnapshot, RenderAssetSnapshot)
{
    let mut scene = CanvasSceneSnapshot::default();
    scene.environment.mode = EnvironmentMode::Disabled;
    scene.camera = Some(CanvasSceneCamera {
        position: [0.0, 0.0, 5.0],
        target: Some([0.0; 3]),
        up: Some([0.0, 1.0, 0.0]),
        rotation_degrees: [0.0; 3],
        cull_mask: CanvasLayerMask::ALL,
        projection: CanvasProjection::Perspective {
            vertical_fov_degrees: 60.0,
            near: 0.1,
            far: 100.0,
        },
    });
    let mut assets = RenderAssetSnapshot::default();
    assets.meshes.push(triangle("count-coarse"));
    // 先实际base引用coarse，使多个LOD physical地址真正复用此页，不仅CPU字符串共享。
    let mut coarse = object("count-base-coarse", "count-coarse", 0);
    coarse.position = [0.0, -0.8, 0.0];
    scene.objects.push(coarse);
    for i in 0..80 {
        let key = format!("count-fine-{i}");
        assets.meshes.push(triangle(&key));
        assets.mesh_lods.push(RenderMeshLodChain {
            base_mesh_key: key.clone(),
            base_revision: 1,
            revision: 1,
            levels: vec![RenderMeshLodLevel {
                mesh_key: "count-coarse".into(),
                revision: 1,
                geometric_error_local: 0.01,
            }],
        });
        let mut object = object(&format!("count-object-{i}"), &key, i);
        if (60..66).contains(&i) {
            object.scale[0] = -object.scale[0];
        }
        if (66..72).contains(&i) {
            object.material.inline_surface.alpha_mode = RenderAlphaMode::Mask;
        }
        if (72..76).contains(&i) {
            object.material.inline_surface.double_sided = false;
        }
        if i >= 76 {
            object.material.inline_surface.alpha_mode = RenderAlphaMode::Blend;
            object.material.inline_surface.base_color[3] = 0.5;
        }
        scene.objects.push(object);
    }
    let mut hidden = object("count-hidden-caster", "count-coarse", 0);
    hidden.visible = false;
    hidden.cast_shadows = true;
    hidden.shadow_caster_policy = CanvasShadowCasterPolicy::CastWhenHidden;
    scene.objects.push(hidden);
    (scene, assets)
}

fn object(id: &str, key: &str, i: u32) -> CanvasSceneObject {
    let mut result = CanvasSceneObject::new(id, CanvasSceneShape::Plane);
    result.mesh_asset = Some(key.into());
    result.position = [
        (i % 12) as f32 * 0.12 - 0.66,
        (i / 12) as f32 * 0.15 - 0.45,
        0.0,
    ];
    result.scale = [0.12; 3];
    result.cast_shadows = false;
    result.layers = CanvasLayerMask::from_bits(if i.is_multiple_of(2) { 1 } else { 2 });
    result.material.inline_surface.double_sided = true;
    result.material.inline_surface.emissive_color = [0.3, 0.5, 0.8];
    result.material.inline_surface.emissive_strength = 1.0;
    result
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn views(
    scene: &CanvasSceneSnapshot,
    masks: [u32; 2],
) -> Vec<RenderCanvasRequest> {
    [
        RenderCanvasProfile::Scene3D,
        RenderCanvasProfile::Game,
        RenderCanvasProfile::Cad,
    ]
    .into_iter()
    .enumerate()
    .map(|(slot, profile)| {
        let mut camera = scene.camera.unwrap();
        camera.cull_mask = CanvasLayerMask::from_bits(if slot < 2 { masks[slot] } else { 3 });
        RenderCanvasRequest {
            auxiliary_outputs: Default::default(),
            id: format!("count-view-{slot}"),
            profile,
            rect: [
                PhysicalCanvasRect::new(0, 0, 41, 65),
                PhysicalCanvasRect::new(43, 3, 25, 23),
                PhysicalCanvasRect::new(72, 0, 25, 65),
            ][slot],
            clear_color: [0.0, 0.0, 0.0, 1.0],
            view_camera: Some(crate::canvas::RenderViewCamera {
                visibility_distance: Default::default(),
                camera,
                cut_revision: 0,
            }),
        }
    })
    .collect()
}
