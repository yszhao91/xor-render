//! 原有限资产/原Context；真实两三角兼容run及1025个空间来源。
use super::*;
use crate::production::{RenderMeshAsset, RenderMeshVertex, RenderSubmesh};

pub(super) fn config(incremental: bool) -> ProductionRendererConfig {
    ProductionRendererConfig {
        spatial_maintenance: if incremental {
            SpatialMaintenanceMode::Incremental
        } else {
            SpatialMaintenanceMode::RefitOnly
        },
        spatial_maintenance_settings: SpatialMaintenanceSettings {
            work_items_per_frame: 512,
            changed_sources_before_rebuild: 1,
            ..Default::default()
        },
        ..f::config(false, true)
    }
}
pub(super) fn input() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let mesh = RenderMeshAsset {
        key: "e89-quad".into(),
        revision: 1,
        animation: None,
        uv1: None,
        vertices: [[-1., -1., 0.], [1., -1., 0.], [1., 1., 0.], [-1., 1., 0.]]
            .into_iter()
            .map(|position| RenderMeshVertex {
                position,
                normal: [0., 0., 1.],
                uv: [0.; 2],
                tangent: [1., 0., 0., 1.],
            })
            .collect::<Vec<_>>()
            .into(),
        indices: vec![0, 1, 2, 0, 2, 3].into(),
        submeshes: [0, 3]
            .into_iter()
            .map(|index_start| RenderSubmesh {
                primitive: Default::default(),
                volume_transform: None,
                uv1_available: false,
                tangent_tex_coord: 0,
                edge_indices: None,
                index_start,
                index_count: 3,
                material_slot: 0,
                default_material: None,
            })
            .collect(),
    };
    let mut scene = CanvasSceneSnapshot {
        camera: Some(camera(0.)),
        ..Default::default()
    };
    scene.environment.mode = EnvironmentMode::Disabled;
    let mut wall = CanvasSceneObject::new("wall", CanvasSceneShape::Plane);
    wall.mesh_asset = Some(mesh.key.clone());
    wall.scale = [2.5, 2.5, 1.];
    wall.layers = CanvasLayerMask::from_bits(1);
    material(&mut wall);
    scene.objects.push(wall);
    for i in 0..1025 {
        let mut object = CanvasSceneObject::new(format!("bulk-{i}"), CanvasSceneShape::Cube);
        object.position = [100. + i as f32, 0., -1.];
        object.scale = [-0.15, 0.2, 0.25];
        object.layers = CanvasLayerMask::from_bits(2);
        material(&mut object);
        scene.objects.push(object);
    }
    let mut front = scene.objects[0].clone();
    front.id = "mask-front".into();
    front.position = [0.4, 0.4, 0.5];
    front.scale = [-0.2, 0.2, 1.];
    front.material.inline_surface.alpha_mode = crate::production::RenderAlphaMode::Mask;
    front.material.inline_surface.base_color[3] = 0.5;
    scene.objects.push(front);
    (
        scene,
        RenderAssetSnapshot {
            meshes: vec![mesh],
            ..Default::default()
        },
    )
}
fn material(object: &mut CanvasSceneObject) {
    object.cast_shadows = true;
    object.material.use_inline = true;
    object.material.inline_surface.unlit = true;
    object.material.inline_surface.double_sided = true;
    object.material.inline_surface.base_color = [0.25, 0.5, 0.75, 1.];
}
fn camera(x: f32) -> CanvasSceneCamera {
    CanvasSceneCamera {
        position: [x, 0., 5.],
        target: Some([x, 0., 0.]),
        up: Some([0., 1., 0.]),
        rotation_degrees: [0.; 3],
        cull_mask: CanvasLayerMask::from_bits(3),
        projection: CanvasProjection::Orthographic {
            vertical_size: 8.,
            near: 0.1,
            far: 100.,
        },
    }
}
pub(super) fn views() -> Vec<RenderCanvasRequest> {
    [(0, 48, 0.), (48, 49, 600.)]
        .into_iter()
        .enumerate()
        .map(|(slot, (x, width, eye_x))| RenderCanvasRequest {
            id: format!("e89-view-{slot}"),
            rect: PhysicalCanvasRect::new(x, 0, width, 65),
            profile: RenderCanvasProfile::Game,
            clear_color: [0., 0., 0., 1.],
            auxiliary_outputs: Default::default(),
            view_camera: Some(RenderViewCamera {
                camera: camera(eye_x),
                cut_revision: 0,
                visibility_distance: Default::default(),
            }),
        })
        .collect()
}
pub(super) fn move_source(renderer: &mut WgpuCanvasRenderer, id: &str, position: [f32; 3]) {
    let base = renderer.scene_revision();
    renderer
        .apply_instance_delta(&crate::canvas_scene::CanvasInstanceDelta {
            base_revision: base,
            revision: base + 1,
            updates: vec![crate::canvas_scene::CanvasInstanceUpdate {
                object_id: id.into(),
                position: Some(position),
                ..Default::default()
            }],
        })
        .unwrap();
}
