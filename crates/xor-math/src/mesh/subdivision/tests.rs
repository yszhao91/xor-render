use super::*;

fn square() -> IndexedTriangleMesh3 {
    IndexedTriangleMesh3 {
        vertices: vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ],
        triangles: vec![[0, 1, 2], [0, 2, 3]],
    }
}

#[test]
fn xor_facade_returns_shared_edge_mesh_and_auditable_counts() {
    let result = subdivide_loop_triangles(
        &square(),
        LoopSubdivisionOptions { iterations: 1 },
        LoopSubdivisionLimits {
            max_input_vertices: 8,
            max_input_triangles: 8,
            max_output_vertices: 16,
            max_output_triangles: 16,
            max_iterations: 2,
        },
    )
    .expect("Xor 数学门面应返回细分网格");

    assert_eq!(result.mesh.vertices.len(), 9);
    assert_eq!(result.mesh.triangles.len(), 8);
    assert_eq!(result.report.input_vertices, 4);
    assert_eq!(result.report.output_triangles, 8);
    assert_eq!(result.mesh.vertices[5], [0.5, 0.5, 0.0]);
}

#[test]
fn xor_facade_preserves_kernel_validation_errors() {
    let mut invalid = square();
    invalid.triangles[1] = [0, 2, 1];

    assert!(matches!(
        subdivide_loop_triangles(
            &invalid,
            LoopSubdivisionOptions { iterations: 1 },
            LoopSubdivisionLimits::default(),
        ),
        Err(LoopSubdivisionError::Kernel(
            rcmg_mesh::LoopSubdivisionError::DuplicateTriangle { triangle: 1 }
        ))
    ));
}
