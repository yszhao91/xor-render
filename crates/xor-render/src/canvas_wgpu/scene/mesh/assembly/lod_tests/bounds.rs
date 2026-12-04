use super::*;
use crate::canvas_wgpu::scene::bounds::SceneBounds;

#[test]
fn full_and_sparse_bounds_keep_all_level_union_under_nonuniform_mirror() {
    let mut scene = scene(1);
    scene.objects[0].scale = [-2.0, 3.0, 0.5];
    let assets = assets();
    let lods = resolve(&assets, &chain());
    let primitives = PrimitiveMeshes::new();
    let mut bounds = SceneBounds::build_with_lods(&scene, &primitives, &assets, &lods).unwrap();
    let initial = bounds.root().unwrap();
    assert_eq!(initial.minimum, [-4.0, 0.0, 0.0]);
    assert_eq!(initial.maximum, [4.0, 6.0, 0.0]);
    scene.objects[0].position = [7.0, -3.0, 1.0];
    let changes = bounds.plan_delta(&scene, &[0]).unwrap().unwrap();
    bounds.commit(changes);
    let rebuilt = SceneBounds::build_with_lods(&scene, &primitives, &assets, &lods).unwrap();
    assert_eq!(bounds.root(), rebuilt.root());
    let base = SceneBounds::build(&scene, &primitives, &assets).unwrap();
    assert_ne!(bounds.root(), base.root());
}
