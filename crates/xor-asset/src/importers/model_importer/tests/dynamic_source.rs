//! 实际选中源、IBM省略规则、三插值和原proof闭包合并合同。
use super::super::*;
use super::dynamic_fixture::{settings, Fixture};
use serde_json::json;
#[test]
fn e79_skinning_source_graph_joint_order_three_interpolations_and_proof_are_complete() {
    let mut f = Fixture::new();
    f.animations();
    let imported = f.import().unwrap();
    let model = decode_model_payload(&imported.data, Default::default()).unwrap();
    let scene = model.dynamic_scene.as_ref().unwrap();
    assert_eq!(model.source_kind, ModelSourceKind::DynamicScene);
    assert_eq!(scene.import_scale, 2.);
    assert_eq!(model.meshes[0].source.node, Some(1));
    // skin节点TRS包括scale0且必须忽略；原绑定空间未乘9/10/11或导入scale。
    assert_eq!(model.meshes[0].vertices.positions[1], [1., 0., 0.]);
    assert_eq!(scene.skins[0].joints, [3, 2]);
    assert_eq!(scene.nodes[2].parent, Some(4));
    assert_eq!(
        scene.skins[0].inverse_bind_matrices[0],
        core::array::from_fn(|c| core::array::from_fn(|r| if c == r { 1. } else { 0. }))
    );
    assert_eq!(
        scene.clips[0]
            .samplers
            .iter()
            .map(|s| s.interpolation)
            .collect::<Vec<_>>(),
        [
            ModelAnimationInterpolation::Step,
            ModelAnimationInterpolation::Linear,
            ModelAnimationInterpolation::CubicSpline
        ]
    );
    let cubic = &scene.clips[0].samplers[2];
    assert_eq!(cubic.times, [0., 2.]);
    assert!(
        matches!(&cubic.values,ModelAnimationValues::Vec3(v) if v.len()==6&&v[4]==[0.;3]&&v[2]==[1.;3])
    );
    let proof = imported.source_proof.unwrap();
    assert_eq!(proof.external.len(), 1);
    assert_eq!(proof.external[0].project_path, "Models/mesh.bin");
    assert!(crate::verify_imported_source_proof(f.root.path(), &f.path, &proof, 1 << 30).is_ok());
    f.bin[0] ^= 1;
    std::fs::write(f.root.path().join("Models/mesh.bin"), &f.bin).unwrap();
    assert!(crate::verify_imported_source_proof(f.root.path(), &f.path, &proof, 1 << 30).is_err());
    f.write();
    assert!(ModelImporter::new()
        .load_model(&f.path, &Default::default())
        .is_err());
    let normalized = ModelImporter::new()
        .with_settings(settings())
        .normalize_options(&ImportOptions::default())
        .unwrap()
        .into_owned();
    assert_eq!(normalized.metadata["model_profile"], "skinned-uv01-v1");
    f.json["animations"][0]["channels"]
        .as_array_mut()
        .unwrap()
        .push(json!({"sampler":0,"target":{"node":4,"path":"translation"}}));
    assert!(f.import().is_err());
}
