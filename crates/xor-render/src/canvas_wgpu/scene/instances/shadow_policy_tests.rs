//! 隐藏投影的真实CPU装配与稀疏政策计划；GPU筛选由集中设备合同证明。
use super::super::{
    bounds::SceneBounds,
    mesh::{PrimitiveMeshes, SceneMesh, build_scene},
};
use super::*;
use crate::{
    canvas_scene::CanvasShadowCasterPolicy as Policy, production::CompiledMaterialLibrary,
};

fn assembled(scene: &CanvasSceneSnapshot, gizmo: CanvasGizmoMode) -> (SceneMesh, SceneBounds) {
    let primitives = PrimitiveMeshes::new();
    let mesh = build_scene(
        scene,
        gizmo,
        &primitives,
        &HashMap::new(),
        &CompiledMaterialLibrary::default(),
        true,
    );
    let bounds = SceneBounds::build(scene, &primitives, &HashMap::new()).unwrap();
    (mesh, bounds)
}

#[test]
fn hidden_caster_geometry_bounds_and_gizmo_keep_distinct_main_visibility() {
    let mut visible = CanvasSceneObject::new("visible", CanvasSceneShape::Cube);
    visible.selected = true;
    let mut hidden = CanvasSceneObject::new("hidden", CanvasSceneShape::Cube);
    hidden.visible = false;
    hidden.selected = true;
    let mut caster = hidden.clone();
    caster.id = "caster".into();
    caster.shadow_caster_policy = Policy::CastWhenHidden;
    caster.position[0] = 20.0;
    let mut disabled = caster.clone();
    disabled.id = "disabled".into();
    disabled.renderable = false;
    let mut closed = caster.clone();
    closed.id = "closed".into();
    closed.cast_shadows = false;
    let mut ignore = CanvasSceneObject::new("ignore", CanvasSceneShape::Cube);
    ignore.shadow_caster_policy = Policy::IgnoreCameraLayers;
    ignore.position[0] = -20.0;
    let scene = CanvasSceneSnapshot {
        objects: vec![visible, hidden, caster, disabled, closed, ignore],
        ..Default::default()
    };
    let (mesh, bounds) = assembled(&scene, CanvasGizmoMode::Move);
    assert_eq!(mesh.visible_objects, 2);
    assert_eq!(mesh.shadow_casters, 3);
    assert_eq!(mesh.shadow_caster_opt_in_count, 2);
    assert_eq!(mesh.gizmo_instances.len(), 1, "作者隐藏对象不生成选中工具");
    assert_eq!(mesh.gizmo_instances[0].1, "visible");
    for (draw, owner) in mesh.instance_objects.iter().enumerate() {
        let expected = match owner.as_deref() {
            Some("visible") | None => 0,
            Some("caster") => 7,
            Some("ignore") => 2,
            _ => panic!("默认隐藏、不可渲染或关闭投影对象不可产生draw"),
        };
        assert_eq!(mesh.instances[draw].shadow_flags(), expected);
        validate_instance(&mesh.instances[draw], "retained").unwrap();
        for invalid_flags in [4, 5, 8] {
            assert!(
                validate_instance(
                    &mesh.instances[draw].with_shadow_flags(invalid_flags),
                    "invalid_policy",
                )
                .is_err()
            );
        }
    }
    for source in [1, 3, 4] {
        assert!(bounds.world_at(source).is_none());
    }
    assert_eq!(bounds.world_at(2).unwrap().maximum[0], 21.0);
    let mut cache = PersistentInstances::default();
    cache.capture(&scene, &mesh, CanvasGizmoMode::Move);
    assert_eq!(
        cache.shadow_caster_opt_in_count(),
        mesh.shadow_caster_opt_in_count
    );
}

#[test]
fn policy_only_plans_reuse_pose_and_publish_opt_in_count_only_on_commit() {
    let mut hidden = CanvasSceneObject::new("hidden", CanvasSceneShape::Plane);
    hidden.visible = false;
    let mut scene = CanvasSceneSnapshot {
        objects: vec![
            CanvasSceneObject::new("draw", CanvasSceneShape::Cube),
            hidden,
        ],
        ..Default::default()
    };
    let (mut mesh, bounds) = assembled(&scene, CanvasGizmoMode::Hidden);
    let mut cache = PersistentInstances::default();
    cache.capture(&scene, &mesh, CanvasGizmoMode::Hidden);
    let root = bounds.root();
    let old = mesh.instances[0];
    let pointer = mesh.vertices.as_ptr();
    scene.objects[0].shadow_caster_policy = Policy::IgnoreCameraLayers;
    scene.objects[1].shadow_caster_policy = Policy::IgnoreCameraLayers;
    for changes in [
        cache
            .plan_with_mesh(&scene, CanvasGizmoMode::Hidden, &mesh)
            .unwrap(),
        cache
            .plan_delta_with_mesh(&scene, &[0, 1], CanvasGizmoMode::Hidden, true, &mesh)
            .unwrap(),
    ] {
        assert_eq!(changes.shadow_caster_opt_in_count(), 1);
        assert_eq!(changes.metadata.len(), 2, "无draw隐藏owner同样收到整数政策");
        assert_eq!(changes.writes.len(), 1);
        assert!(!changes.has_pose_changes && !changes.sources_remapped);
        assert!(changes.transforms.is_empty() && changes.materials.is_empty());
        let next = changes.writes[0].1;
        assert_eq!(
            (next.model, next.normal, next.tint),
            (old.model, old.normal, old.tint)
        );
        assert_eq!(next.layer_data, [1, 1, 2, 0]);
    }
    assert_eq!(
        cache.shadow_caster_opt_in_count(),
        0,
        "丢弃计划不提前更新需求"
    );
    assert_eq!(mesh.shadow_caster_opt_in_count, 0);
    assert_eq!(bounds.root(), root);
    assert_eq!(mesh.vertices.as_ptr(), pointer);
    let retry = cache
        .plan_delta_with_mesh(&scene, &[0, 1], CanvasGizmoMode::Hidden, true, &mesh)
        .unwrap();
    for (draw, instance) in &retry.writes {
        mesh.replace_instance(*draw as usize, *instance);
    }
    cache.commit(retry);
    assert_eq!(cache.shadow_caster_opt_in_count(), 1);
    let stable = cache
        .plan_delta_with_mesh(&scene, &[0, 1], CanvasGizmoMode::Hidden, true, &mesh)
        .unwrap();
    assert!(stable.metadata.is_empty() && stable.writes.is_empty());
    scene.objects[1].shadow_caster_policy = Policy::CastWhenHidden;
    assert!(
        cache
            .plan_delta_with_mesh(&scene, &[1], CanvasGizmoMode::Hidden, true, &mesh)
            .is_none(),
        "新增隐藏几何必须完整装配"
    );
    let (next_mesh, _) = assembled(&scene, CanvasGizmoMode::Hidden);
    cache.capture(&scene, &next_mesh, CanvasGizmoMode::Hidden);
    assert_eq!(cache.shadow_caster_opt_in_count(), 2);
    scene.objects[1].shadow_caster_policy = Policy::CameraVisible;
    assert!(
        cache
            .plan_delta_with_mesh(&scene, &[1], CanvasGizmoMode::Hidden, true, &next_mesh)
            .is_none(),
        "移除隐藏几何同样需要结构计划"
    );
}
