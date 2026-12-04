use super::has_flat_surface_owner;
use crate::production::{RenderMeshAsset, RenderMeshVertex, RenderPrimitiveBinding, RenderSubmesh};
use std::sync::Arc;

#[test]
fn qualifies_different_face_planes_inside_one_submesh() {
    let points_normals = [
        ([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        ([1.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
        ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
        ([2.0, 0.0, 0.0], [1.0, 0.0, 0.0]),
        ([2.0, 1.0, 0.0], [1.0, 0.0, 0.0]),
        ([2.0, 1.0, 1.0], [1.0, 0.0, 0.0]),
        ([2.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
    ];
    let mesh = RenderMeshAsset {
        key: "two-planar-faces".into(),
        revision: 1,
        vertices: Arc::from(
            points_normals
                .into_iter()
                .map(|(position, normal)| RenderMeshVertex {
                    position,
                    normal,
                    uv: [0.0; 2],
                    tangent: [1.0, 0.0, 0.0, 1.0],
                })
                .collect::<Vec<_>>(),
        ),
        indices: Arc::from([0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7]),
        uv1: None,
        submeshes: Vec::new(),
        animation: None,
    };
    let first = submesh(0, 6, &[0, 1, 1, 2, 2, 3, 3, 0]);
    let second = submesh(6, 6, &[4, 5, 5, 6, 6, 7, 7, 4]);
    let combined = submesh(0, 12, &[0, 1, 1, 2, 2, 3, 3, 0, 4, 5, 5, 6, 6, 7, 7, 4]);
    let invalid_cross_face = submesh(0, 12, &[0, 1, 1, 2, 2, 3, 3, 0, 3, 4]);

    assert!(has_flat_surface_owner(&mesh, &first));
    assert!(has_flat_surface_owner(&mesh, &second));
    assert!(has_flat_surface_owner(&mesh, &combined));
    assert!(!has_flat_surface_owner(&mesh, &invalid_cross_face));
}

fn submesh(index_start: u32, index_count: u32, edges: &[u32]) -> RenderSubmesh {
    RenderSubmesh {
        primitive: RenderPrimitiveBinding::Surface,
        edge_indices: Some(Arc::from(edges)),
        index_start,
        index_count,
        material_slot: 0,
        uv1_available: false,
        tangent_tex_coord: 0,
        volume_transform: None,
        default_material: None,
    }
}
