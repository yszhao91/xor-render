//! 手写作者几何与完整RGBA链；没有独立Shader或CPU渲染镜像。
use super::*;
use crate::canvas_scene::{CanvasLayerMask, CanvasProjection, CanvasSceneCamera, EnvironmentMode};

pub(super) fn input() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let mut scene = CanvasSceneSnapshot::default();
    scene.environment.mode = EnvironmentMode::Disabled;
    scene.camera = Some(CanvasSceneCamera {
        position: [0., 0., 5.],
        target: Some([0.; 3]),
        up: Some([0., 1., 0.]),
        rotation_degrees: [0.; 3],
        cull_mask: CanvasLayerMask::ALL,
        projection: CanvasProjection::Perspective {
            vertical_fov_degrees: 60.,
            near: 0.1,
            far: 100.,
        },
    });
    let mut assets = RenderAssetSnapshot::default();
    assets.meshes.push(triangle("revision-coarse"));
    for source in 0..24 {
        let key = format!("revision-fine-{source}");
        assets.meshes.push(triangle(&key));
        assets.mesh_lods.push(RenderMeshLodChain {
            base_mesh_key: key.clone(),
            base_revision: 1,
            revision: 1,
            levels: vec![RenderMeshLodLevel {
                mesh_key: "revision-coarse".into(),
                revision: 1,
                geometric_error_local: 0.01,
            }],
        });
        let mut object =
            CanvasSceneObject::new(format!("revision-object-{source}"), CanvasSceneShape::Plane);
        object.mesh_asset = Some(key);
        object.position = [
            (source % 6) as f32 * 0.42 - 1.05,
            (source / 6) as f32 * 0.42 - 0.63,
            0.,
        ];
        object.scale = [0.35; 3];
        object.cast_shadows = false;
        object.material.inline_surface.double_sided = true;
        object.material.inline_surface.emissive_color = [1.; 3];
        object.material.inline_surface.emissive_strength = 1.;
        object.material.inline_textures.emissive = Some("revision-image".into());
        scene.objects.push(object);
    }
    assets.textures.push(texture(1, [210, 30, 40, 255]));
    (scene, assets)
}
fn triangle(key: &str) -> RenderMeshAsset {
    RenderMeshAsset {
        animation: None,
        key: key.into(),
        revision: 1,
        uv1: None,
        vertices: [[-0.5, -0.5, 0.], [0.5, -0.5, 0.], [0., 0.5, 0.]]
            .map(|position| RenderMeshVertex {
                position,
                normal: [0., 0., 1.],
                tangent: [1., 0., 0., 1.],
                uv: [position[0] + 0.5, position[1] + 0.5],
            })
            .into(),
        indices: Arc::from([0u32, 1, 2]),
        submeshes: vec![RenderSubmesh {
            primitive: Default::default(),
            volume_transform: None,
            index_start: 0,
            index_count: 3,
            material_slot: 0,
            uv1_available: false,
            tangent_tex_coord: 0,
            edge_indices: None,
            default_material: None,
        }],
    }
}
pub(super) fn texture(revision: u64, color: [u8; 4]) -> RenderTextureAsset {
    RenderTextureAsset {
        key: "revision-image".into(),
        revision,
        srgb: false,
        mip_provenance: None,
        cooked_bc7: None,
        mips: [4, 2, 1]
            .map(|size| RenderTextureMip {
                width: size,
                height: size,
                rgba8: (0..size * size)
                    .flat_map(|_| color)
                    .collect::<Vec<_>>()
                    .into(),
            })
            .into(),
    }
}
