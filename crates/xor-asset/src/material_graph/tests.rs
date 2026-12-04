//! 真.mat8/Cook/cache与严格图门同一合同；不以CPU像素模拟GPU图。
use super::*;
use crate::{AssetId, ImportOptions, ImportPipeline, MaterialImporter, MaterialPayload};
use std::sync::Arc;

fn graph() -> MaterialGraph {
    use MaterialGraphOperation as Op;
    MaterialGraph::new(
        vec![
            MaterialGraphNode {
                id: 9,
                operation: Op::Constant {
                    value: MaterialGraphValue::Scalar(0.37),
                },
            },
            MaterialGraphNode {
                id: 3,
                operation: Op::Uv { tex_coord: 1 },
            },
            MaterialGraphNode {
                id: 5,
                operation: Op::Sample {
                    slot: MaterialGraphTextureSlot::BaseColor,
                    uv: Some(3),
                },
            },
            MaterialGraphNode {
                id: 7,
                operation: Op::Swizzle {
                    input: 5,
                    components: vec![0, 1, 2],
                },
            },
        ],
        MaterialGraphSurfaceOutput {
            base_color: Some(7),
            roughness: Some(9),
            ..Default::default()
        },
    )
}

#[test]
fn e91_material_dag_real_cook_identity_types_and_derivative_boundary() {
    use MaterialGraphOperation as Op;
    let author = Arc::new(graph());
    let first = shared_material_graph_program(author.clone()).unwrap();
    assert!(Arc::ptr_eq(
        &first,
        &shared_material_graph_program(author.clone()).unwrap()
    ));
    assert!(Arc::ptr_eq(first.author_graph(), &author));
    assert!(first.uses_uv1());
    assert_eq!(first.texture_mask(), 1);
    assert_eq!(first.instructions().len(), 4);
    let encoded = serde_json::to_vec(&author).unwrap();
    assert!(!String::from_utf8(encoded.clone())
        .unwrap()
        .contains("compiled"));
    let decoded: MaterialGraph = serde_json::from_slice(&encoded).unwrap();
    assert_eq!(
        first.digest(),
        compile_material_graph(&decoded, Default::default())
            .unwrap()
            .digest()
    );
    let weak = Arc::downgrade(&first);
    drop(first);
    assert!(weak.upgrade().is_none(), "弱memo不能延长已释放IR寿命");

    let mut invalid = graph();
    invalid.nodes[0].operation = Op::Add { a: 9, b: 9 };
    assert!(compile_material_graph(&invalid, Default::default()).is_err());
    invalid = graph();
    invalid.outputs.metallic = Some(7);
    assert!(compile_material_graph(&invalid, Default::default()).is_err());
    invalid = graph();
    invalid.nodes.push(MaterialGraphNode {
        id: 11,
        operation: Op::Swizzle {
            input: 5,
            components: vec![0, 1],
        },
    });
    invalid.nodes.push(MaterialGraphNode {
        id: 13,
        operation: Op::Add { a: 11, b: 3 },
    });
    invalid.nodes.push(MaterialGraphNode {
        id: 15,
        operation: Op::Sample {
            slot: MaterialGraphTextureSlot::Emissive,
            uv: Some(13),
        },
    });
    assert!(
        compile_material_graph(&invalid, Default::default()).is_err(),
        "间接Sample依赖也不可进入UV-prelude"
    );
    invalid = graph();
    invalid.nodes[0].operation = Op::Constant {
        value: MaterialGraphValue::Scalar(f32::NAN),
    };
    assert!(compile_material_graph(&invalid, Default::default()).is_err());
    assert!(compile_material_graph(
        &graph(),
        MaterialGraphLimits {
            max_working_bytes: 4095,
            ..Default::default()
        }
    )
    .is_err());
    let mut target = Some(MaterialGraphOverride::Graph(author));
    let before = target.clone();
    assert!(MaterialGraphEdit::Connect {
        node: 5,
        port: MaterialGraphInputPort::Uv,
        source: 7
    }
    .apply_to(&mut target)
    .is_err());
    assert_eq!(target, before);
    MaterialGraphEdit::Disable.apply_to(&mut target).unwrap();
    assert_eq!(target, Some(MaterialGraphOverride::Disabled));

    let payload = MaterialPayload {
        schema: crate::MATERIAL_SCHEMA_V12.into(),
        name: "节点材质".into(),
        graph: Some(MaterialGraphOverride::Graph(Arc::new(graph()))),
        ..Default::default()
    };
    payload.validate().unwrap();
    let text = toml::to_string(&payload).unwrap();
    assert_eq!(MaterialPayload::from_toml_str(&text).unwrap(), payload);
    let old = MaterialPayload::default();
    assert!(!serde_json::to_string(&old).unwrap().contains("graph"));
    let mut old_schema = payload.clone();
    old_schema.schema = "xor-material/7".into();
    assert!(old_schema.validate().is_err());
    let dir = tempfile::TempDir::new().unwrap();
    std::fs::create_dir(dir.path().join("Assets")).unwrap();
    let path = dir.path().join("Assets/graph.mat");
    std::fs::write(&path, &text).unwrap();
    let id = AssetId::from_virtual_path("Assets/graph.mat");
    let mut pipeline = ImportPipeline::new()
        .with_metadata_root(dir.path())
        .unwrap();
    pipeline.register_importer(Arc::new(MaterialImporter::new()));
    let cold = pipeline
        .cook_or_reuse_as(
            id,
            &path,
            &ImportOptions::default(),
            "material-v1",
            16 << 20,
        )
        .unwrap();
    let cold_proof = cold.source_proof.as_ref().expect("材质主源应有内容证明");
    assert_eq!(cold_proof.main.bytes, text.len() as u64);
    assert!(cold_proof.external.is_empty());
    assert_eq!(pipeline.cook_artifact_cache_stats().producer_calls, 1);
    drop(pipeline);
    let mut pipeline = ImportPipeline::new()
        .with_metadata_root(dir.path())
        .unwrap();
    pipeline.register_importer(Arc::new(MaterialImporter::new()));
    let warm = pipeline
        .cook_or_reuse_as(
            id,
            &path,
            &ImportOptions::default(),
            "material-v1",
            16 << 20,
        )
        .unwrap();
    let warm_proof = warm
        .source_proof
        .as_ref()
        .expect("缓存命中应保留材质主源证明");
    assert_eq!(warm_proof, cold_proof);
    assert_eq!(warm.version, cold.version);
    assert_eq!(warm.data, cold.data);
    assert_eq!(pipeline.cook_artifact_cache_stats().producer_calls, 0);
    assert_eq!(pipeline.cook_artifact_cache_stats().hits, 1);
    std::fs::write(&path, "schema='xor-material/12'\nname='错误'\n[graph]\nmode='graph'\n[graph.graph.outputs]\nroughness=99\n").unwrap();
    assert!(pipeline
        .cook_or_reuse_as(
            id,
            &path,
            &ImportOptions::default(),
            "material-v1",
            16 << 20
        )
        .is_err());
}
