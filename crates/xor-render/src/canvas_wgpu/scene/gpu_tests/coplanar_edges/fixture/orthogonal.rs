//! 共享冻结R5相机的双正交面GPU探针网格。
use super::{Input, Transform, Vertex};
use sha2::{Digest, Sha256};

pub(in crate::canvas_wgpu::scene::gpu_tests::coplanar_edges) fn with_orthogonal_surfaces(
    mut input: Input,
) -> (Input, String) {
    let vertices = [
        ([-1.0, -1.0, 0.0], [0.0, 0.0, 1.0]),
        ([0.0, -1.0, 0.0], [0.0, 0.0, 1.0]),
        ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
        ([-1.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
        ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0]),
        ([0.0, 1.0, 0.0], [1.0, 0.0, 0.0]),
        ([0.0, 1.0, 1.0], [1.0, 0.0, 0.0]),
        ([0.0, -1.0, 1.0], [1.0, 0.0, 0.0]),
    ];
    let indices = [0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7];
    let edges = [0, 1, 1, 2, 2, 3, 3, 0, 4, 5, 5, 6, 6, 7, 7, 4];
    input.mesh_key = "synthetic-orthogonal-cad-faces".into();
    input.vertices = vertices
        .into_iter()
        .map(|(position, normal)| Vertex {
            position,
            normal,
            uv: [0.0; 2],
            tangent: [1.0, 0.0, 0.0, 1.0],
        })
        .collect();
    input.indices = indices.to_vec();
    input.edge_indices = edges.to_vec();
    input.transform = Transform {
        position: [0.0; 3],
        rotation: [0.0; 3],
        scale: [1.0; 3],
    };
    input.double_sided = false;

    let contract = serde_json::json!({
        "schema": "xor.synthetic-orthogonal-owner/v1",
        "camera_sha256": input.camera_sha256,
        "space_length_unit": "uu (1 uu = 1 cm)",
        "vertices": vertices,
        "indices": indices,
        "edge_indices": edges,
    });
    let contract = serde_json::to_vec(&contract).unwrap();
    (input, format!("{:x}", Sha256::digest(contract)))
}
