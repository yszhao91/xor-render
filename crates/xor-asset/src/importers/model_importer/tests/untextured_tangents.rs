//! 真实镜像邻面与 UV 退化桥面：不放宽贴图/作者切线，也不丢蒙皮面角配对。
use super::super::*;
use super::fixture::Source;

fn source() -> Source {
    Source {
        positions: vec![
            [0., 0., 0.],
            [1., 0., 0.],
            [0., 1., 0.],
            [1., 1., 0.],
            [2., 1., 0.],
        ],
        normals: Some(vec![[0., 0., 1.]; 5]),
        tangents: None,
        uvs: Some(vec![[0., 0.], [1., 0.], [0., 1.], [2., 0.], [2., 1.]]),
        indices: vec![0, 1, 2, 1, 4, 3, 0, 1, 3],
        mode: 4,
        normal_texture: None,
    }
}

fn vertex_data(source: &Source) -> VertexData {
    VertexData {
        positions: source.positions.clone(),
        normals: source.normals.clone().unwrap(),
        tangents: Vec::new(),
        uvs: source.uvs.clone().unwrap(),
        uv1: Vec::new(),
    }
}

#[test]
fn untextured_uv_degenerate_bridge_cooks_defined_frames_and_keeps_healthy_mikk_bits() {
    let source = source();
    let generated = tangents::generate(&vertex_data(&source), &source.indices);
    // 原分支将缺角补为 +1，而健康继承角保留原手性；必须检查原 GPU
    // 实际收到的完整三个 w，不能 flatten 丢掉 None 后漏掉真实冲突。
    let signs = generated[6..]
        .iter()
        .map(|t| t.map_or(1., |t| t[3]))
        .collect::<Vec<_>>();
    assert!(
        signs.windows(2).any(|pair| pair[0] != pair[1]),
        "原逐角 fallback 必须复现同面混合 w：{generated:?}"
    );
    let model = source.import_glb(&Default::default()).unwrap();
    let mesh = &model.meshes[0];
    for (corner, &index) in mesh.indices.iter().enumerate() {
        let index = index as usize;
        let source_index = source.indices[corner] as usize;
        assert_eq!(
            mesh.vertices.positions[index],
            source.positions[source_index]
        );
        assert_eq!(
            mesh.vertices.uvs[index],
            source.uvs.as_ref().unwrap()[source_index]
        );
        let tangent = mesh.vertices.tangents[index];
        if corner < 6 {
            assert_eq!(
                tangent.map(f32::to_bits),
                generated[corner].unwrap().map(f32::to_bits)
            );
        } else {
            assert_eq!(
                tangent,
                geometry::untextured_tangent(source.normals.as_ref().unwrap()[source_index])
            );
        }
    }
    for face in mesh.indices.as_chunks::<3>().0 {
        let sign = mesh.vertices.tangents[face[0] as usize][3];
        assert!(face
            .iter()
            .all(|&i| mesh.vertices.tangents[i as usize][3] == sign));
    }
    let bytes = encode_model_payload(&model, Default::default()).unwrap();
    validate_encoded_model_payload(&bytes, Default::default()).unwrap();
    assert_eq!(
        decode_model_payload(&bytes, Default::default()).unwrap(),
        model
    );
}

#[test]
fn uv_degenerate_bridge_does_not_relax_normal_texture_or_authored_tangent_contracts() {
    let mut normal_mapped = source();
    normal_mapped.normal_texture = Some(0);
    let error = normal_mapped
        .import(&Default::default())
        .unwrap_err()
        .to_string();
    assert!(error.contains("手性") || error.contains("退化"), "{error}");
    let mut authored = source();
    authored.tangents = Some(vec![[1., 0., 0., 1.]; 5]);
    authored.tangents.as_mut().unwrap()[1][3] = -1.;
    assert!(authored
        .import(&Default::default())
        .unwrap_err()
        .to_string()
        .contains("手性不一致"));
}

#[test]
fn uv_degenerate_untextured_completion_preserves_skin_corner_rows() {
    let source = source();
    let rows = (0..5)
        .map(|index| {
            let mut joints = [0; 8];
            joints[0] = index;
            let mut weights = [0.; 8];
            weights[0] = 1.;
            ModelSkinVertex { joints, weights }
        })
        .collect::<Vec<_>>();
    let (vertices, indices, _, skin) = geometry::complete_skinned_uvs(
        source.positions.clone(),
        source.normals.clone(),
        None,
        geometry::GeometryUvs {
            uv0: source.uvs.clone(),
            uv1: None,
            normal_set: 0,
        },
        source.indices.clone(),
        true,
        false,
        ModelTangentPolicy::Strict,
        Some(rows.clone()),
    )
    .unwrap();
    let skin = skin.unwrap();
    for (corner, &index) in indices.iter().enumerate() {
        let original = source.indices[corner] as usize;
        assert_eq!(
            vertices.positions[index as usize],
            source.positions[original]
        );
        assert_eq!(
            vertices.uvs[index as usize],
            source.uvs.as_ref().unwrap()[original]
        );
        assert_eq!(skin[index as usize], rows[original]);
    }
}
