//! 稀疏预览对照完整作者根；纯计划拒绝或Drop不得改变树与pose。
use super::*;
use std::collections::HashSet;

#[test]
fn sparse_future_root_merges_both_siblings_and_shrinks_without_publishing_nodes() {
    let mut scene = CanvasSceneSnapshot {
        objects: (0..8)
            .map(|i| {
                let mut object =
                    CanvasSceneObject::new(format!("part-{i}"), CanvasSceneShape::Cube);
                object.position[0] = i as f32 * 10.0;
                object
            })
            .collect(),
        ..Default::default()
    };
    let primitives = PrimitiveMeshes::new();
    let mut bounds = SceneBounds::build(&scene, &primitives, &HashMap::new()).unwrap();
    let initial = bounds.root();
    let pointer = bounds.nodes.as_ptr();
    scene.objects[0].position[0] = 200.0;
    scene.objects[1].position[0] = -100.0;
    scene.objects[7].position[0] = 21.0;
    let changes = bounds
        .plan_delta(&scene, &HashSet::from([7, 1, 0]))
        .unwrap()
        .unwrap();
    let future = bounds.preview_root(&changes);
    assert_eq!(
        future,
        SceneBounds::build(&scene, &primitives, &HashMap::new())
            .unwrap()
            .root()
    );
    assert_eq!(bounds.root(), initial);
    assert_eq!(bounds.records[0].pose[0][0], 0.0);
    assert_eq!(bounds.nodes.as_ptr(), pointer);
    bounds.commit(changes);
    assert_eq!(bounds.root(), future);
    scene.objects[0].position[0] = 8.0;
    scene.objects[1].position[0] = 9.0;
    let changes = bounds
        .plan_delta(&scene, &HashSet::from([0, 1]))
        .unwrap()
        .unwrap();
    assert_eq!(
        bounds.preview_root(&changes),
        SceneBounds::build(&scene, &primitives, &HashMap::new())
            .unwrap()
            .root()
    );
    assert_eq!(bounds.preview_root(&BoundsChanges::empty()), bounds.root());
}
