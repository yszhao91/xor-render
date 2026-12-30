//! 真实原mesh冷缓存的生产投影；不写私有mask/另扫一份候选golden。
use super::*;
use crate::{
    canvas_scene::{CanvasGizmoMode, CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot},
    canvas_wgpu::{
        camera::OrbitCamera,
        scene::mesh::{build_scene, PrimitiveMeshes},
    },
    production::CompiledMaterialLibrary,
};
use std::collections::HashMap;

#[test]
fn cold_future_mesh_preserves_four_masks_and_local_shadow_projection() {
    for (double_sided, mirrored, expected) in [
        (false, false, 1),
        (false, true, 2),
        (true, false, 4),
        (true, true, 8),
    ] {
        let mut object = CanvasSceneObject::new("actual-static", CanvasSceneShape::Cube);
        object.material.use_inline = true;
        object.material.inline_surface.double_sided = double_sided;
        object.scale = if mirrored { [-1., 1., 1.] } else { [1.; 3] };
        let mesh = build_scene(
            &CanvasSceneSnapshot {
                objects: vec![object],
                ..Default::default()
            },
            CanvasGizmoMode::Hidden,
            &PrimitiveMeshes::new(),
            &HashMap::new(),
            &CompiledMaterialLibrary::default(),
            true,
        );
        let actual = MainLayerDemand::cold(&mesh, RenderCanvasProfile::Cad);
        assert_eq!(actual.direct_surface_mask(), expected);
        assert_eq!(
            actual.with_local_shadows(true).direct_surface_mask(),
            expected
        );
        assert_eq!(mesh.main_layer_demands[0].direct_surface_mask(), expected);
        for profile in [
            RenderCanvasProfile::Cad,
            RenderCanvasProfile::Scene3D,
            RenderCanvasProfile::Game,
        ] {
            let request = crate::canvas::RenderCanvasRequest {
                id: "required-visible-raster".into(),
                profile,
                rect: crate::canvas::PhysicalCanvasRect::new(0, 0, 32, 32),
                clear_color: [0.; 4],
                view_camera: None,
                auxiliary_outputs: Default::default(),
            };
            let views =
                FrameViewsPlan::plan(&[request], [32, 32], &OrbitCamera::default(), u32::MAX)
                    .unwrap();
            let demand = MainLayerDemand::from_mesh_with_reflection_probes(
                &mesh,
                &views,
                false,
                false,
                crate::canvas_scene::CanvasDisplayStyle::Shaded,
            );
            assert_eq!(
                demand.visible_surface_mask(),
                if profile == RenderCanvasProfile::Cad {
                    0
                } else {
                    expected
                }
            );
            assert_eq!(
                demand.with_local_shadows(true).visible_surface_mask(),
                demand.visible_surface_mask()
            );
        }
    }
}

#[test]
fn empty_mesh_or_absent_renderable_views_cannot_demand_a_direct_slot() {
    let empty = SceneMesh::default();
    assert_eq!(
        MainLayerDemand::cold(&empty, RenderCanvasProfile::Cad).direct_surface_mask(),
        0
    );
    let views = FrameViewsPlan::plan(&[], [32, 32], &OrbitCamera::default(), u32::MAX).unwrap();
    assert!(!views.has_renderable_views());
    let mut object = CanvasSceneObject::new("actual", CanvasSceneShape::Cube);
    object.material.use_inline = true;
    let mesh = build_scene(
        &CanvasSceneSnapshot {
            objects: vec![object],
            ..Default::default()
        },
        CanvasGizmoMode::Hidden,
        &PrimitiveMeshes::new(),
        &HashMap::new(),
        &CompiledMaterialLibrary::default(),
        true,
    );
    assert_ne!(mesh.main_layer_demands[0].direct_surface_mask(), 0);
    assert_eq!(
        MainLayerDemand::from_mesh_with_reflection_probes(
            &mesh,
            &views,
            false,
            false,
            crate::canvas_scene::CanvasDisplayStyle::ShadedEdges
        )
        .direct_surface_mask(),
        0
    );
}

#[test]
fn mixed_cad_game_does_not_add_editor_only_gizmo_slot_to_visible_surface() {
    let mut object = CanvasSceneObject::new("mirrored-selected-author", CanvasSceneShape::Cube);
    object.material.use_inline = true;
    object.material.inline_surface.double_sided = true;
    object.scale = [-1., 1., 1.];
    object.selected = true;
    let mesh = build_scene(
        &CanvasSceneSnapshot {
            objects: vec![object],
            ..Default::default()
        },
        CanvasGizmoMode::Move,
        &PrimitiveMeshes::new(),
        &HashMap::new(),
        &CompiledMaterialLibrary::default(),
        true,
    );
    assert!(!mesh.gizmo_instances.is_empty(), "必须实际构造原工具几何");
    // 作者双面镜像槽=8，原工具双面非镜像槽=4；Game不消费工具。
    assert_eq!(mesh.main_layer_demands[0].direct_surface_mask(), 12);
    assert_eq!(mesh.main_layer_demands[1].direct_surface_mask(), 8);
    for (profiles, direct, visible) in [
        (
            vec![RenderCanvasProfile::Cad, RenderCanvasProfile::Game],
            12,
            8,
        ),
        (
            vec![
                RenderCanvasProfile::Cad,
                RenderCanvasProfile::Scene3D,
                RenderCanvasProfile::Game,
            ],
            12,
            12,
        ),
        (vec![RenderCanvasProfile::Game], 8, 8),
        (vec![RenderCanvasProfile::Cad], 12, 0),
    ] {
        let requests = profiles
            .into_iter()
            .enumerate()
            .map(|(index, profile)| crate::canvas::RenderCanvasRequest {
                id: format!("mixed-slot-{index}"),
                profile,
                rect: crate::canvas::PhysicalCanvasRect::new(index as u32 * 32, 0, 32, 32),
                clear_color: [0.; 4],
                view_camera: None,
                auxiliary_outputs: Default::default(),
            })
            .collect::<Vec<_>>();
        let views =
            FrameViewsPlan::plan(&requests, [96, 32], &OrbitCamera::default(), u32::MAX).unwrap();
        for style in [
            crate::canvas_scene::CanvasDisplayStyle::Shaded,
            crate::canvas_scene::CanvasDisplayStyle::Wireframe,
        ] {
            let actual = MainLayerDemand::from_mesh_with_reflection_probes(
                &mesh, &views, false, false, style,
            );
            assert_eq!(actual.direct_surface_mask(), direct);
            assert_eq!(actual.visible_surface_mask(), visible);
        }
    }
}

#[test]
fn opaque_sun_does_not_inherit_masked_raster_slots() {
    let mut a = CanvasSceneObject::new("opaque", CanvasSceneShape::Cube);
    a.material.use_inline = true;
    let mut b = CanvasSceneObject::new("cutout", CanvasSceneShape::Cube);
    b.material.use_inline = true;
    b.material.inline_surface.double_sided = true;
    b.material.inline_surface.alpha_mode = RenderAlphaMode::Mask;
    let mesh = build_scene(
        &CanvasSceneSnapshot {
            objects: vec![a, b],
            ..Default::default()
        },
        CanvasGizmoMode::Hidden,
        &PrimitiveMeshes::new(),
        &HashMap::new(),
        &CompiledMaterialLibrary::default(),
        true,
    );
    let demand = MainLayerDemand::cold(&mesh, RenderCanvasProfile::Game);
    assert_eq!(demand.direct_surface_mask(), 5);
    assert_eq!(demand.sun_mask, 1);
    assert_eq!(demand.with_local_shadows(true).sun_mask, 0);
}
