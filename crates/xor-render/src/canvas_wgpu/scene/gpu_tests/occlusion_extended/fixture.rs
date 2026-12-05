//! 独立公共输入fixture；不从selection Shader反算期望资格或深度。
use super::*;

pub(super) fn camera(perspective: bool) -> CanvasSceneCamera {
    CanvasSceneCamera {
        cull_mask: crate::canvas_scene::CanvasLayerMask::default_camera(),
        position: [0.0, 0.0, 5.0],
        rotation_degrees: [0.0; 3],
        target: Some([0.0; 3]),
        up: Some([0.0, 1.0, 0.0]),
        projection: if perspective {
            CanvasProjection::Perspective {
                vertical_fov_degrees: 55.0,
                near: 0.1,
                far: 100.0,
            }
        } else {
            CanvasProjection::Orthographic {
                vertical_size: 6.0,
                near: 0.1,
                far: 100.0,
            }
        },
    }
}

pub(super) fn cubes(count: usize) -> CanvasSceneSnapshot {
    CanvasSceneSnapshot {
        camera: Some(camera(false)),
        objects: (0..count)
            .map(|i| {
                let variant = if i < 129 { 0 } else { (i - 129) % 3 + 1 };
                let mut object =
                    CanvasSceneObject::new(format!("cube-{i:03}"), CanvasSceneShape::Cube);
                object.position = [
                    (i % 15) as f32 * 0.3 - 2.1,
                    (i / 15) as f32 * 0.3 - 1.8,
                    0.0,
                ];
                object.scale = [if variant >= 2 { -0.22 } else { 0.22 }, 0.22, 0.22];
                object.material.inline_surface.double_sided = variant % 2 == 1;
                // 每来源有独立材质数值槽，避免测试改一行无意影响其他来源。
                object.material.inline_surface.base_color =
                    [0.25 + i as f32 / 2048.0, 0.5, 0.75, 1.0];
                object
            })
            .collect(),
        ..Default::default()
    }
}

pub(super) fn views(extent: [u32; 2]) -> Vec<OcclusionViewDesc> {
    vec![OcclusionViewDesc {
        slot: 0,
        rect: [0, 0, extent[0], extent[1]],
    }]
}

pub(super) fn requests(views: &[OcclusionViewDesc]) -> Vec<RenderCanvasRequest> {
    views
        .iter()
        .map(|view| RenderCanvasRequest {
            auxiliary_outputs: Default::default(),
            view_camera: None,
            id: format!("M1-extended-slot{}", view.slot),
            rect: PhysicalCanvasRect::new(view.rect[0], view.rect[1], view.rect[2], view.rect[3]),
            profile: RenderCanvasProfile::Scene3D,
            clear_color: [0.0, 0.0, 0.0, 1.0],
        })
        .collect()
}

/// 独立来源资格：这些有界fixtures所有Opaque真实网格都低于96indices，无CPU遮挡判断。
pub(super) fn source_ids(snapshot: &CanvasSceneSnapshot, interaction: bool) -> BTreeSet<String> {
    snapshot
        .objects
        .iter()
        .filter(|o| {
            o.visible
                && o.renderable
                && o.material.inline_surface.alpha_mode == RenderAlphaMode::Opaque
                && (!interaction || (!o.selected && !o.hovered))
        })
        .map(|o| o.id.clone())
        .collect()
}
