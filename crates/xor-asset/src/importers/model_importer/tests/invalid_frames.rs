//! 显式来源帧验证与GLB二进制入口，避免只覆盖缺失属性的成功路径。
use super::fixture::Source;

#[test]
fn glb_uses_the_same_flat_corner_and_tangent_contract_as_gltf() {
    let mut source = Source::triangle();
    source.uvs = Some(vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]);
    assert_eq!(
        source.import_glb(&Default::default()).unwrap(),
        source.import(&Default::default()).unwrap()
    );
}

#[test]
fn explicit_normal_tangent_and_topology_failures_are_not_silently_repaired() {
    let mut source = Source::triangle();
    source.normals = Some(vec![[0.0, 0.0, 1.0]; 3]);
    source.tangents = Some(vec![[1.0, 0.0, 0.0, 1.0]; 3]);
    let mut invalid = source.tangents.clone().unwrap();
    invalid[1][3] = -1.0;
    source.tangents = Some(invalid);
    assert!(source
        .import(&Default::default())
        .unwrap_err()
        .to_string()
        .contains("手性"));
    source.tangents = Some(vec![[0.0, 0.0, 1.0, 1.0]; 3]);
    assert!(source
        .import(&Default::default())
        .unwrap_err()
        .to_string()
        .contains("不正交"));
    source.tangents = Some(vec![[0.0, 0.0, 0.0, 1.0]; 3]);
    assert!(source.import(&Default::default()).is_err());
    source.tangents = None;
    source.normals = Some(vec![[0.0; 3]; 3]);
    assert!(source.import(&Default::default()).is_err());
    source.normals = None;
    source.indices[0] = 9;
    assert!(source
        .import(&Default::default())
        .unwrap_err()
        .to_string()
        .contains("越界"));
    source.indices = vec![0, 1, 2];
    for mode in [0, 1, 2, 3] {
        source.mode = mode;
        assert!(source
            .import(&Default::default())
            .unwrap_err()
            .to_string()
            .contains("拓扑"));
    }
}
