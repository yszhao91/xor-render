use super::*;
use crate::DVec3;

#[test]
fn stable_mesh_ray_api_preserves_triangle_identity_and_distance_order() {
    let ray = Ray3::new(DVec3::ZERO, DVec3::Z).unwrap();
    let vertices = [
        DVec3::new(-1.0, -1.0, 4.0),
        DVec3::new(1.0, -1.0, 4.0),
        DVec3::new(0.0, 1.0, 4.0),
    ];
    let triangles = [[0, 1, 2]];
    let hits = ray_triangle_mesh(
        &ray,
        &vertices,
        &triangles,
        TriangleMeshRayQueryLimits::default(),
    )
    .unwrap();
    assert_eq!(hits[0].triangle_index, 0);
    assert_eq!(hits[0].hit.distance, 4.0);
}
