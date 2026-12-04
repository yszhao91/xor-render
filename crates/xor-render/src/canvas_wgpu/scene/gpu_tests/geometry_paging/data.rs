//! 作者平面LOD与A/B/A、透明、交互边线输入；不从GPU输出反向构造期望。
use super::*;
use crate::{
    canvas_scene::{CanvasProjection, CanvasSceneCamera, EnvironmentMode},
    production::{
        RenderAlphaMode, RenderMeshAsset, RenderMeshLodChain, RenderMeshLodLevel, RenderMeshVertex,
        RenderSubmesh,
    },
};

pub(super) fn grid(key: &str, cells: u32, revision: u64) -> RenderMeshAsset {
    let mut vertices = Vec::new();
    for y in 0..=cells {
        for x in 0..=cells {
            let u = x as f32 / cells as f32;
            let v = y as f32 / cells as f32;
            vertices.push(RenderMeshVertex {
                position: [2.0 * u - 1.0, 2.0 * v - 1.0, revision as f32 * 0.001],
                normal: [0.0, 0.0, 1.0],
                uv: [u, v],
                tangent: [1.0, 0.0, 0.0, 1.0],
            });
        }
    }
    let mut indices = Vec::new();
    for y in 0..cells {
        for x in 0..cells {
            let a = y * (cells + 1) + x;
            indices.extend([a, a + 1, a + cells + 2, a, a + cells + 2, a + cells + 1]);
        }
    }
    let count = indices.len() as u32;
    RenderMeshAsset {
        animation: None,
        uv1: None,
        key: key.into(),
        revision,
        vertices: vertices.into(),
        indices: indices.into(),
        submeshes: vec![RenderSubmesh {
            primitive: Default::default(),
            volume_transform: None,
            uv1_available: false,
            tangent_tex_coord: 0,
            index_start: 0,
            index_count: count,
            material_slot: 0,
            default_material: None,
            edge_indices: None,
        }],
    }
}

fn scene() -> CanvasSceneSnapshot {
    let mut result = CanvasSceneSnapshot::default();
    result.environment.mode = EnvironmentMode::Disabled;
    result.camera = Some(CanvasSceneCamera {
        cull_mask: crate::canvas_scene::CanvasLayerMask::default_camera(),
        position: [0.0, 0.0, 8.0],
        target: Some([0.0; 3]),
        up: Some([0.0, 1.0, 0.0]),
        rotation_degrees: [0.0; 3],
        projection: CanvasProjection::Perspective {
            vertical_fov_degrees: 60.0,
            near: 0.1,
            far: 100.0,
        },
    });
    result
}

pub(super) fn lod() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let assets = RenderAssetSnapshot {
        meshes: vec![grid("fine", 48, 1), grid("coarse", 1, 1)],
        mesh_lods: vec![RenderMeshLodChain {
            base_mesh_key: "fine".into(),
            base_revision: 1,
            revision: 1,
            levels: vec![RenderMeshLodLevel {
                mesh_key: "coarse".into(),
                revision: 1,
                geometric_error_local: 0.125,
            }],
        }],
        ..Default::default()
    };
    let mut scene = scene();
    for (id, position) in [("near", [-0.3, 0.0, 5.0]), ("far", [3.0, 0.0, -12.0])] {
        let mut object = CanvasSceneObject::new(id, CanvasSceneShape::Plane);
        object.mesh_asset = Some("fine".into());
        object.position = position;
        object.scale = [0.4; 3];
        object.cast_shadows = false;
        object.material.inline_surface.emissive_color = [0.25, 0.5, 1.0];
        object.material.inline_surface.emissive_strength = 1.0;
        object.material.inline_surface.double_sided = true;
        scene.objects.push(object);
    }
    // Sphere与Plane完整适配一页并相邻，保证实际可交换页内MDI，不只测试singleton。
    for (id, shape, x) in [
        ("cube", CanvasSceneShape::Cube, -0.7),
        ("sphere", CanvasSceneShape::Sphere, 0.0),
        ("plane", CanvasSceneShape::Plane, 0.7),
    ] {
        let mut object = CanvasSceneObject::new(id, shape);
        object.position = [x, -0.6, 4.0];
        object.scale = [0.15; 3];
        object.cast_shadows = false;
        object.material.inline_surface.double_sided = true;
        scene.objects.push(object);
    }
    (scene, assets)
}

pub(super) fn consumers() -> CanvasSceneSnapshot {
    let mut scene = scene();
    for (id, mode, color) in [
        ("ordered-a0", RenderAlphaMode::Opaque, [1.0, 0.1, 0.1, 1.0]),
        ("ordered-b", RenderAlphaMode::Mask, [0.1, 1.0, 0.1, 1.0]),
        ("ordered-a1", RenderAlphaMode::Opaque, [0.1, 0.1, 1.0, 1.0]),
    ] {
        let mut object = CanvasSceneObject::new(id, CanvasSceneShape::Cube);
        object.position = [-0.45, 0.0, 4.5];
        object.scale = [0.3; 3];
        object.selected = id == "ordered-b";
        object.hovered = id == "ordered-a1";
        let surface = &mut object.material.inline_surface;
        surface.base_color = color;
        surface.alpha_mode = mode;
        surface.double_sided = true;
        scene.objects.push(object);
    }
    for (id, shape, x) in [
        ("sphere", CanvasSceneShape::Sphere, 0.4),
        ("plane", CanvasSceneShape::Plane, 0.0),
    ] {
        let mut object = CanvasSceneObject::new(id, shape);
        object.position = [x, -0.5, 4.0];
        object.scale = [0.3; 3];
        object.material.inline_surface.double_sided = true;
        scene.objects.push(object);
    }
    for (id, z, color) in [
        ("blend-near", 5.0, [1.0, 0.2, 0.1, 0.4]),
        ("blend-far", 4.7, [0.1, 0.2, 1.0, 0.5]),
    ] {
        let mut object = CanvasSceneObject::new(id, CanvasSceneShape::Cube);
        object.position = [0.2, 0.0, z];
        object.scale = [0.35; 3];
        object.material.inline_surface.base_color = color;
        object.material.inline_surface.alpha_mode = RenderAlphaMode::Blend;
        object.material.inline_surface.double_sided = true;
        scene.objects.push(object);
    }
    scene
}

pub(super) fn version(revision: u64) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let mut scene = scene();
    let mut object = CanvasSceneObject::new("versioned", CanvasSceneShape::Plane);
    object.mesh_asset = Some("versioned".into());
    object.position = [0.0, 0.0, 5.0];
    object.scale = [0.8; 3];
    object.material.inline_surface.unlit = true;
    object.material.inline_surface.base_color = [0.4, 0.8, 1.0, 1.0];
    object.material.inline_surface.double_sided = true;
    scene.objects.push(object);
    (
        scene,
        RenderAssetSnapshot {
            meshes: vec![grid("versioned", 8, revision)],
            ..Default::default()
        },
    )
}
