//! 实际源文件导入后验证几何和MikkTSpace语义，不用固定数组冒充Importer运行。
use super::super::*;
use super::fixture::Source;

fn near(a: f32, b: f32) {
    assert!((a - b).abs() < 1e-5, "{a} != {b}");
}
fn check_frame(mesh: &MeshData) {
    for (normal, tangent) in mesh.vertices.normals.iter().zip(&mesh.vertices.tangents) {
        near(normal.iter().map(|v| v * v).sum::<f32>(), 1.0);
        near(tangent[..3].iter().map(|v| v * v).sum::<f32>(), 1.0);
        near(normal.iter().zip(tangent).map(|(n, t)| n * t).sum(), 0.0);
        assert_eq!(tangent[3].abs(), 1.0);
    }
}

#[test]
fn missing_normals_generate_slope_flat_faces_and_split_shared_hard_edges() {
    let source = Source::triangle();
    let model = source.import(&Default::default()).unwrap();
    let mesh = &model.meshes[0];
    check_frame(mesh);
    for normal in &mesh.vertices.normals {
        near(normal[0], 0.0);
        near(normal[1], -std::f32::consts::FRAC_1_SQRT_2);
        near(normal[2], std::f32::consts::FRAC_1_SQRT_2);
    }
    let mut source = Source::triangle();
    source.positions = vec![
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
    ];
    source.indices = vec![0, 1, 2, 0, 3, 1];
    // 缺NORMAL时提供的TANGENT按glTF规则忽略，不能覆盖新生成的各面切线空间。
    source.tangents = Some(vec![[0.0, 0.0, 1.0, 1.0]; 4]);
    let model = source.import(&Default::default()).unwrap();
    let mesh = &model.meshes[0];
    assert_eq!(mesh.vertices.positions.len(), 6);
    assert_eq!(mesh.indices.len(), 6);
    check_frame(mesh);
    for &index in &mesh.indices[..3] {
        assert_eq!(mesh.vertices.normals[index as usize], [0.0, 0.0, 1.0]);
    }
    for &index in &mesh.indices[3..] {
        assert_eq!(mesh.vertices.normals[index as usize], [0.0, 1.0, 0.0]);
    }
}

#[test]
fn mikk_generates_mirrored_uv_handedness_and_splits_shared_corner_spaces() {
    let mut source = Source::triangle();
    source.positions = vec![
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [1.0, 1.0, 0.0],
    ];
    source.normals = Some(vec![[0.0, 0.0, 1.0]; 4]);
    source.uvs = Some(vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [0.0, 0.0]]);
    source.indices = vec![0, 1, 2, 1, 3, 2];
    source.normal_texture = Some(0);
    let model = source.import(&Default::default()).unwrap();
    let mesh = &model.meshes[0];
    check_frame(mesh);
    assert_eq!(
        mesh.vertices.positions.len(),
        6,
        "共享来源的不同手性必须拆顶点"
    );
    for &index in &mesh.indices[..3] {
        assert_eq!(mesh.vertices.tangents[index as usize][3], 1.0);
    }
    for &index in &mesh.indices[3..] {
        assert_eq!(mesh.vertices.tangents[index as usize][3], -1.0);
    }
    assert_eq!(mesh.material_index, Some(0));
}

#[test]
fn triangle_strip_fan_and_negative_import_scale_preserve_authored_front_faces() {
    for mode in [5, 6] {
        let mut source = Source::triangle();
        source.positions = if mode == 5 {
            vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [1.0, 1.0, 0.0],
            ]
        } else {
            vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
            ]
        };
        source.indices = vec![0, 1, 2, 3];
        source.mode = mode;
        let model = source.import(&Default::default()).unwrap();
        let mesh = &model.meshes[0];
        assert_eq!(mesh.indices.len(), 6);
        check_frame(mesh);
        assert!(mesh.vertices.normals.iter().all(|n| *n == [0.0, 0.0, 1.0]));
    }
    let mut source = Source::triangle();
    source.positions[2] = [0.0, 1.0, 0.0];
    source.normals = Some(vec![[0.0, 0.0, 1.0]; 3]);
    source.tangents = Some(vec![[1.0, 0.0, 0.0, 1.0]; 3]);
    let model = source
        .import(&ModelImportSettings {
            scale: -2.0,
            ..Default::default()
        })
        .unwrap();
    let mesh = &model.meshes[0];
    check_frame(mesh);
    assert!(mesh.vertices.normals.iter().all(|n| *n == [0.0, 0.0, -1.0]));
    assert!(mesh
        .vertices
        .tangents
        .iter()
        .all(|t| *t == [-1.0, 0.0, 0.0, -1.0]));
    let face = &mesh.indices[..3];
    let a = mesh.vertices.positions[face[0] as usize];
    let b = mesh.vertices.positions[face[1] as usize];
    let c = mesh.vertices.positions[face[2] as usize];
    assert!((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]) < 0.0);
}

#[test]
fn missing_uv_disabled_generation_and_degenerate_geometry_fail_explicitly() {
    let mut source = Source::triangle();
    source.normal_texture = Some(0);
    assert!(source
        .import(&Default::default())
        .unwrap_err()
        .to_string()
        .contains("UV"));
    source.uvs = Some(vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]);
    assert!(source
        .import(&ModelImportSettings {
            generate_tangents: false,
            ..Default::default()
        })
        .unwrap_err()
        .to_string()
        .contains("关闭"));
    source.uvs = Some(vec![[0.0; 2]; 3]);
    assert!(source
        .import(&Default::default())
        .unwrap_err()
        .to_string()
        .contains("退化"));
    source.normal_texture = Some(1);
    assert!(source
        .import(&Default::default())
        .unwrap_err()
        .to_string()
        .contains("UV1"));
    source.normal_texture = None;
    source.positions[2] = [2.0, 0.0, 0.0];
    assert!(source
        .import(&Default::default())
        .unwrap_err()
        .to_string()
        .contains("退化"));
    let source = Source::triangle();
    for scale in [0.0, f32::NAN, f32::INFINITY] {
        assert!(source
            .import(&ModelImportSettings {
                scale,
                ..Default::default()
            })
            .is_err());
    }
}
