//! 真实GeometryFamily/原分页/实例预算；不以CPU组装自证GPU像素正确。
pub(in crate::canvas_wgpu::scene) mod mixed;
use super::*;
use crate::production::{RenderMeshVertex, RenderPrimitiveBinding, RenderSubmesh};
pub(in crate::canvas_wgpu::scene) fn line_asset() -> RenderMeshAsset {
    RenderMeshAsset {
        key: "native".into(),
        revision: 1,
        animation: None,
        uv1: None,
        vertices: [[-1.0, -2.8 / 96.0, 0.0], [1.0, -2.8 / 96.0, 0.0]]
            .map(|position| RenderMeshVertex {
                position,
                normal: [0.0, 0.0, 1.0],
                uv: [0.0; 2],
                tangent: [1.0, 0.0, 0.0, 1.0],
            })
            .into(),
        indices: Vec::<u32>::new().into(),
        submeshes: vec![RenderSubmesh {
            primitive: RenderPrimitiveBinding::AuthoredLinesNative,
            edge_indices: Some(vec![0, 1].into()),
            index_start: 0,
            index_count: 0,
            material_slot: 0,
            uv1_available: false,
            tangent_tex_coord: 0,
            volume_transform: None,
            default_material: None,
        }],
    }
}
fn scene() -> CanvasSceneSnapshot {
    CanvasSceneSnapshot {
        objects: (0..2)
            .map(|i| {
                let mut o = CanvasSceneObject::new(format!("line-{i}"), CanvasSceneShape::Cube);
                o.mesh_asset = Some("native".into());
                o.scale = if i == 0 { [1.; 3] } else { [-2., 3., 1.] };
                o
            })
            .collect(),
        ..Default::default()
    }
}
fn build(scene: &CanvasSceneSnapshot) -> SceneMesh {
    build_scene(
        scene,
        CanvasGizmoMode::Hidden,
        &PrimitiveMeshes::new(),
        &HashMap::from([("native".into(), line_asset())]),
        &CompiledMaterialLibrary::default(),
        true,
    )
}
#[test]
fn zero_triangle_line_family_is_shared_with_independent_instances_and_no_casters() {
    let mesh = build(&scene());
    assert_eq!(
        (
            mesh.vertices.len(),
            mesh.indices.len(),
            mesh.triangle_count()
        ),
        (2, 2, 0)
    );
    assert_eq!(mesh.instances.len(), 2);
    assert!(mesh.has_authored_lines);
    assert!(!mesh.has_opaque_surfaces);
    assert_eq!(mesh.shadow_casters, 0);
    assert!(
        mesh.batches
            .iter()
            .all(|b| b.indices.is_empty() && !b.edge_indices.is_empty() && !b.casts_shadow)
    );
    let draws = mesh.authored_line_draws().collect::<Vec<_>>();
    assert_eq!(draws.len(), 2);
    assert!(
        draws
            .iter()
            .all(|(_, g, _)| g.triangles.is_empty() && g.edges.len() == 2)
    );
    assert_ne!(mesh.instance_objects[0], mesh.instance_objects[1]);
}
#[test]
fn native_plan_charges_only_two_vertices_and_one_pair_and_rejects_low_budget() {
    let asset = line_asset();
    let same = asset.clone();
    let plan = super::super::lod::LodGeometryPlan::new([&asset, &same], [0, 0], 144).unwrap();
    assert_eq!(
        (plan.geometries.len(), plan.vertex_count, plan.index_count),
        (1, 2, 2)
    );
    assert_eq!(
        (plan.required_vertex_bytes, plan.required_index_bytes),
        (144, 8)
    );
    assert!(super::super::lod::LodGeometryPlan::new([&asset], [0, 0], 143).is_err());
}
#[test]
fn inline_alpha_change_cannot_bypass_native_cold_policy_in_sparse_numeric_path() {
    let mut scene = scene();
    let mesh = build(&scene);
    let mut cache = crate::canvas_wgpu::scene::instances::PersistentInstances::default();
    cache.capture(&scene, &mesh, CanvasGizmoMode::Hidden);
    scene.objects[0].material.inline_surface.base_color[3] = 0.5;
    // 冷shader要求Opaque alpha1；普通numeric路径必须交回Full以返回typed错误。
    assert!(
        cache
            .plan_delta(&scene, &[0], CanvasGizmoMode::Hidden, true)
            .is_none()
    );
}

#[test]
fn native_geometry_cancel_keeps_source_and_conservative_unknown_bounds_survive_pose_delta() {
    use std::sync::atomic::AtomicBool;
    let asset = line_asset();
    let before = asset.clone();
    let cancel = AtomicBool::new(true);
    assert!(
        super::super::lod::LodGeometryPlan::new_cancellable(
            [&asset],
            [0, 0],
            u64::MAX,
            Some(&cancel)
        )
        .is_err()
    );
    assert_eq!(asset, before);
    let mut scene = scene();
    let mut bounds = crate::canvas_wgpu::scene::bounds::SceneBounds::build(
        &scene,
        &PrimitiveMeshes::new(),
        &HashMap::from([("native".into(), asset)]),
    )
    .unwrap();
    assert!(bounds.world_records().all(|(_, _, bound)| bound.is_none()));
    scene.objects[0].position = [1000., 2000., -3000.];
    let plan = bounds.plan_delta(&scene, &[0]).unwrap().unwrap();
    bounds.commit(plan);
    assert!(
        bounds.world_records().all(|(_, _, bound)| bound.is_none()),
        "1px屏幕覆盖无世界常量边界证明时，不能因TRS delta偷变成假精确box"
    );
}
