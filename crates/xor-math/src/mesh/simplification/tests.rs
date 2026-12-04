use super::*;

fn octahedron() -> IndexedTriangleMesh3 {
    IndexedTriangleMesh3 {
        vertices: vec![
            [0.0, 0.0, 1.0],
            [0.0, 0.0, -1.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [-1.0, 0.0, 0.0],
            [0.0, -1.0, 0.0],
        ],
        triangles: vec![
            [0, 2, 3],
            [0, 3, 4],
            [0, 4, 5],
            [0, 5, 2],
            [1, 3, 2],
            [1, 4, 3],
            [1, 5, 4],
            [1, 2, 5],
        ],
    }
}

fn tetrahedron() -> IndexedTriangleMesh3 {
    IndexedTriangleMesh3 {
        vertices: vec![
            [1.0, 1.0, 1.0],
            [-1.0, -1.0, 1.0],
            [-1.0, 1.0, -1.0],
            [1.0, -1.0, -1.0],
        ],
        triangles: vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]],
    }
}

fn options(target_triangle_count: usize) -> MeshSimplificationOptions {
    MeshSimplificationOptions {
        target_triangle_count,
        maximum_error: 100.0,
        weld_tolerance: 1.0e-7,
        preserve_boundaries: false,
        feature_angle_degrees: 179.0,
        maximum_collapses: 4,
    }
}

#[test]
fn octahedron_reduces_without_duplicate_faces_or_invalid_indices() {
    let mesh = octahedron();
    let mut options = options(6);
    options.maximum_collapses = 1;
    let result =
        simplify_indexed_triangle_mesh(&mesh, options, MeshSimplificationLimits::default())
            .unwrap();
    assert_eq!(
        result.report.source_fingerprint,
        rcmg_mesh::mesh_content_fingerprint(&rcmg_mesh::IndexedTriangleMesh {
            vertices: mesh.vertices.clone(),
            triangles: mesh.triangles.clone(),
        })
    );
    assert_eq!(result.report.result_triangle_count, 6);
    assert!(result.report.target_reached);
    assert!(
        result
            .mesh
            .triangles
            .iter()
            .flatten()
            .all(|index| *index < result.mesh.vertices.len())
    );
    let mut keys = result.mesh.triangles.clone();
    keys.iter_mut().for_each(|face| face.sort_unstable());
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), result.mesh.triangles.len());
    assert_eq!(
        result,
        simplify_indexed_triangle_mesh(&mesh, options, MeshSimplificationLimits::default())
            .unwrap()
    );
}

#[test]
fn requested_limits_and_invalid_target_are_reported_before_kernel_work() {
    let mesh = octahedron();
    let error = simplify_indexed_triangle_mesh(
        &mesh,
        options(6),
        MeshSimplificationLimits {
            max_vertices: 5,
            ..MeshSimplificationLimits::default()
        },
    )
    .unwrap_err();
    assert_eq!(
        error,
        MeshSimplificationError::VertexBudget {
            requested: 6,
            maximum: 5
        }
    );

    let error =
        simplify_indexed_triangle_mesh(&mesh, options(9), MeshSimplificationLimits::default())
            .unwrap_err();
    assert_eq!(error, MeshSimplificationError::InvalidOptions);
}

#[test]
fn tetrahedron_cannot_collapse_into_duplicate_opposite_faces() {
    let result = simplify_indexed_triangle_mesh(
        &tetrahedron(),
        options(2),
        MeshSimplificationLimits::default(),
    )
    .unwrap();
    assert_eq!(result.report.collapse_count, 0);
    assert_eq!(result.report.result_triangle_count, 4);
    assert!(!result.report.target_reached);
}
