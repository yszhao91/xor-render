use super::*;
use crate::canvas_wgpu::transforms::transform_point;
use crate::production::RenderMeshVertex;
use std::collections::HashSet;

#[test]
fn hundred_thousand_objects_refit_one_percent_without_full_bound_scan() {
    let mut scene = CanvasSceneSnapshot {
        objects: (0..100_000)
            .map(|index| {
                let mut object =
                    CanvasSceneObject::new(format!("part-{index}"), CanvasSceneShape::Cube);
                object.position = [
                    (index % 1000) as f32 * 3.0,
                    0.0,
                    (index / 1000) as f32 * 3.0,
                ];
                object
            })
            .collect(),
        ..Default::default()
    };
    let primitives = PrimitiveMeshes::new();
    let mut bounds = SceneBounds::build(&scene, &primitives, &HashMap::new()).unwrap();
    let nodes_pointer = bounds.nodes.as_ptr();
    let records_pointer = bounds.records.as_ptr();
    let dirty = (0..1000).collect::<HashSet<_>>();
    scene.objects[0].selected = true;
    assert_eq!(bounds.plan_delta(&scene, &dirty).unwrap().unwrap().len(), 0);
    for index in &dirty {
        scene.objects[*index].position[1] = 2.0;
    }
    let plan = bounds.plan_delta(&scene, &dirty).unwrap().unwrap();
    assert_eq!(plan.len(), 1000);
    assert!(bounds.commit(plan) <= 17_000);
    assert_eq!(bounds.nodes.as_ptr(), nodes_pointer);
    assert_eq!(bounds.records.as_ptr(), records_pointer);
    assert_eq!(
        bounds.root(),
        SceneBounds::build(&scene, &primitives, &HashMap::new())
            .unwrap()
            .root()
    );
    scene.objects[0].position = [-20_000.0, 500.0, 0.0];
    let plan = bounds
        .plan_delta(&scene, &HashSet::from([0]))
        .unwrap()
        .unwrap();
    assert!(bounds.commit(plan) <= 17);
    assert_eq!(bounds.root().unwrap().minimum[0], -20_001.0);
    scene.objects[0].position = [0.0, 2.0, 0.0];
    let plan = bounds
        .plan_delta(&scene, &HashSet::from([0]))
        .unwrap()
        .unwrap();
    bounds.commit(plan);
    assert_eq!(
        bounds.root(),
        SceneBounds::build(&scene, &primitives, &HashMap::new())
            .unwrap()
            .root()
    );
    scene.objects.reverse();
    assert!(
        bounds
            .plan_delta(&scene, &HashSet::from([0]))
            .unwrap()
            .is_none()
    );
}

#[test]
fn offset_asset_bounds_include_mirrored_rotated_nonuniform_geometry_and_exclude_hidden_objects() {
    let positions = [[100.0, -3.0, 2.0], [120.0, 4.0, 8.0], [110.0, 8.0, -7.0]];
    let asset = RenderMeshAsset {
        animation: None,
        uv1: None,
        key: "offset".into(),
        revision: 1,
        indices: vec![0, 1, 2].into(),
        submeshes: vec![],
        vertices: positions
            .map(|position| RenderMeshVertex {
                position,
                normal: [0.0, 1.0, 0.0],
                uv: [0.0; 2],
                tangent: [1.0, 0.0, 0.0, 1.0],
            })
            .to_vec()
            .into(),
    };
    let assets = HashMap::from([(asset.key.clone(), asset)]);
    let mut object = CanvasSceneObject::new("part", CanvasSceneShape::Cube);
    object.mesh_asset = Some("offset".into());
    object.position = [1000.0, -20.0, 0.0];
    object.rotation_degrees = [20.0, 35.0, -15.0];
    object.scale = [-2.0, 0.5, 3.0];
    let mut hidden = CanvasSceneObject::new("hidden", CanvasSceneShape::Cube);
    hidden.position = [-1_000_000.0; 3];
    hidden.visible = false;
    let scene = CanvasSceneSnapshot {
        objects: vec![object.clone(), hidden],
        ..Default::default()
    };
    let bounds = SceneBounds::build(&scene, &PrimitiveMeshes::new(), &assets)
        .unwrap()
        .root()
        .unwrap();
    for local in positions {
        let world = transform_point(object_transform(&object), local);
        for (axis, value) in [world.x, world.y, world.z].iter().enumerate() {
            assert!(*value >= bounds.minimum[axis] && *value <= bounds.maximum[axis]);
        }
    }
    assert!(bounds.minimum[0] > 500.0);
}

#[test]
fn invalid_numeric_bounds_do_not_partially_commit_and_empty_scene_is_valid() {
    let mut scene = CanvasSceneSnapshot {
        objects: vec![CanvasSceneObject::new("part", CanvasSceneShape::Cube)],
        ..Default::default()
    };
    let bounds = SceneBounds::build(&scene, &PrimitiveMeshes::new(), &HashMap::new()).unwrap();
    let root = bounds.root();
    scene.objects[0].position[0] = f32::INFINITY;
    assert!(bounds.plan_delta(&scene, &HashSet::from([0])).is_err());
    assert_eq!(bounds.root(), root);
    let invalid = Aabb::from_points([[f32::NAN; 3], [0.0; 3]].into_iter());
    assert!(
        world_bounds(
            invalid,
            &CanvasSceneObject::new("bad", CanvasSceneShape::Cube)
        )
        .is_err()
    );
    assert!(
        SceneBounds::build(
            &CanvasSceneSnapshot::default(),
            &PrimitiveMeshes::new(),
            &HashMap::new()
        )
        .unwrap()
        .root()
        .is_none()
    );
}
