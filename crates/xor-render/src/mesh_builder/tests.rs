use super::*;

#[test]
fn test_cube_mesh() {
    let (vertices, indices) = MeshBuilder::cube(2.0);
    assert_eq!(vertices.len(), 24); // 6 faces * 4 vertices
    assert_eq!(indices.len(), 36); // 6 faces * 2 triangles * 3 indices
}

#[test]
fn test_plane_mesh() {
    let (vertices, indices) = MeshBuilder::plane(10.0);
    assert_eq!(vertices.len(), 4);
    assert_eq!(indices.len(), 6); // 2 triangles * 3 indices
    let a = vertices[indices[0] as usize].position;
    let b = vertices[indices[1] as usize].position;
    let c = vertices[indices[2] as usize].position;
    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let ac = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let normal_y = ab[2] * ac[0] - ab[0] * ac[2];
    assert!(normal_y > 0.0, "平面正面必须朝向 +Y");
}

#[test]
fn test_sphere_mesh() {
    let (vertices, indices) = MeshBuilder::sphere(1.0, 16, 16);
    assert_eq!(vertices.len(), (16 + 1) * (16 + 1));
    assert_eq!(indices.len(), 16 * 16 * 6);
}

#[test]
fn sphere_front_faces_agree_with_outward_surface_normals() {
    let (vertices, indices) = MeshBuilder::sphere(1.0, 24, 16);
    let mut tested = 0;
    for &[a, b, c] in indices.as_chunks::<3>().0 {
        let point = |index: u32| {
            let [x, y, z] = vertices[index as usize].position;
            rcmg_game::Vec3::new(x, y, z)
        };
        let a = point(a);
        let b = point(b);
        let c = point(c);
        let normal = (b - a).cross(c - a);
        if normal.length_squared() > 1.0e-12 {
            assert!(normal.dot(a + b + c) > 0.0, "球面不能绘制内侧而剔除外侧");
            tested += 1;
        }
    }
    assert!(tested > 500);
}
