//! 独立解析平面及非共面cell：材质平滑法线与物理几何法线职责不能互换。
use super::*;
use crate::HeightfieldLimits;
#[test]
fn rectangular_plane_keeps_original_vertex_bits_and_both_domain_endpoints() {
    let source = HeightfieldPayload::from_heights(
        5,
        3,
        (0..3)
            .flat_map(|z| (0..5).map(move |x| x as f32 * 0.25 + z as f32 * 0.5))
            .collect::<Vec<_>>()
            .into(),
        HeightfieldLimits::default(),
    )
    .unwrap();
    let size = [8., 2., 8.];
    let normal = normalized([-0.25, 1., -0.25]).unwrap();
    for uv in [[0., 0.], [1., 1.], [0.125, 0.25], [0.7, 0.8]] {
        let frame = source.material_frame_sample(size, uv).unwrap().unwrap();
        assert!((frame.local_position[1] - (2. * uv[0] + 2. * uv[1])).abs() < 1e-6);
        assert!(frame
            .smooth_normal_local
            .iter()
            .zip(normal)
            .all(|(a, b)| (a - b).abs() < 1e-6));
    }
    assert!(source
        .material_frame_sample(size, [-0.01, 0.5])
        .unwrap()
        .is_none());
    assert!(source.material_frame_sample(size, [f32::NAN, 0.5]).is_err());
}
#[test]
fn noncoplanar_height_uses_fine_triangle_while_normal_uses_four_fine_vertices() {
    let source = HeightfieldPayload::from_heights(
        3,
        3,
        vec![0., 0., 0., 0., 1., 0., 0., 0., 0.].into(),
        HeightfieldLimits::default(),
    )
    .unwrap();
    let size = [2., 2., 2.];
    let frame = source
        .material_frame_sample(size, [0.4, 0.4])
        .unwrap()
        .unwrap();
    assert!(
        (frame.local_position[1] - 1.2).abs() < 1e-6,
        "不能用双线性1.28冒充fine三角"
    );
    let physical = source.surface_sample(size, [-0.2, -0.2]).unwrap().unwrap();
    assert!((frame.smooth_normal_local[1] - physical.geometric_normal[1]).abs() > 0.1);
    let vertex = generated_heightfield_grid_vertex(
        3,
        3,
        |x, z| source.heights()[(z * 3 + x) as usize],
        size,
        1,
        1,
    )
    .unwrap();
    assert_eq!(vertex.normal, [0., 1., 0.]);
    assert_eq!(vertex.position, [0., 2., 0.]);
    assert_eq!(vertex.tangent, [1., 0., 0., -1.]);
}
