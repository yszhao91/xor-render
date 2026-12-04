//! 当前Cook Artifact与Ready必须来自同一次作者；Graph/Native复用唯一映射。
use super::*;
use xor_asset::{MaterialProgramArtifact, MaterialProgramSource, MATERIAL_SCHEMA_V12};

fn native(suffix: &str) -> MaterialProgramArtifact {
    MaterialProgramArtifact::Wgsl {
        interface: Default::default(),
        abi: xor_xsl::native_wgsl::ABI_VERSION.into(),
        source: Arc::from(format!(
            "fn material(i:XorSurfaceInput,p:XorMaterialParameters)->XorSurface{{var r=XorSurface();r.roughness=p.roughness;r.connected=4u;return r;}}{suffix}"
        )),
    }
}

#[test]
fn current_cooked_native_maps_base_instance_inherit_disable_and_exact_ready() {
    let artifact = native("");
    let payload = MaterialPayload {
        artifact: Some(artifact.clone().into()),
        program: Some(MaterialProgramSource::Wgsl {
            interface: Default::default(),
            path: "shaders/material.wgsl".into(),
        }),
        ..Default::default()
    };
    assert_eq!(payload.schema, MATERIAL_SCHEMA_V12);
    let compiled = xor_asset::compile_material_program(&artifact, "ready.wgsl").unwrap();
    let ImportedRenderMaterial::Material(base) = material_from_payload_with_compiled_program(
        "base",
        1,
        &payload,
        str::to_string,
        Some(compiled.clone()),
    )
    .unwrap() else {
        panic!()
    };
    assert!(Arc::ptr_eq(base.surface_program().unwrap(), &compiled));
    let ImportedRenderMaterial::Material(convenient) =
        material_from_payload("base", 1, &payload, str::to_string).unwrap()
    else {
        panic!()
    };
    assert_eq!(
        convenient.program.as_ref().unwrap().digest(),
        compiled.digest()
    );
    let mut children = Vec::new();
    for (key, payload) in [
        (
            "inherit",
            MaterialPayload {
                parent: Some("base".into()),
                ..Default::default()
            },
        ),
        (
            "off",
            MaterialPayload {
                parent: Some("inherit".into()),
                graph: Some(MaterialGraphOverride::Disabled),
                ..Default::default()
            },
        ),
        (
            "replace",
            MaterialPayload {
                parent: Some("off".into()),
                ..payload.clone()
            },
        ),
    ] {
        let ImportedRenderMaterial::Instance(child) =
            material_from_payload(key, 2, &payload, str::to_string).unwrap()
        else {
            panic!()
        };
        children.push(child);
    }
    let library =
        super::super::CompiledMaterialLibrary::compile(&super::super::RenderAssetSnapshot {
            materials: vec![base],
            material_instances: children,
            ..Default::default()
        });
    assert!(library.issues().is_empty(), "{:?}", library.issues());
    assert!(Arc::ptr_eq(
        library.get("inherit").unwrap().program.as_ref().unwrap(),
        &compiled
    ));
    assert!(library.get("off").unwrap().program.is_none());
    assert_eq!(
        library
            .get("replace")
            .unwrap()
            .program
            .as_ref()
            .unwrap()
            .digest(),
        compiled.digest()
    );
}

#[test]
fn mapper_rejects_missing_mismatched_extra_program_and_old_schema_without_program() {
    let artifact = native("");
    let compiled = xor_asset::compile_material_program(&artifact, "ready.wgsl").unwrap();
    let payload = MaterialPayload {
        artifact: Some(artifact.into()),
        program: Some(MaterialProgramSource::Wgsl {
            interface: Default::default(),
            path: "shaders/material.wgsl".into(),
        }),
        ..Default::default()
    };
    assert!(
        material_from_payload_with_compiled_program("x", 1, &payload, str::to_string, None)
            .is_err()
    );
    let changed = MaterialPayload {
        artifact: Some(native("\n").into()),
        ..payload.clone()
    };
    assert!(material_from_payload_with_compiled_program(
        "x",
        1,
        &changed,
        str::to_string,
        Some(compiled.clone())
    )
    .is_err());
    assert!(material_from_payload_with_compiled_program(
        "x",
        1,
        &MaterialPayload::default(),
        str::to_string,
        Some(compiled)
    )
    .is_err());
    let old = MaterialPayload {
        schema: "xor-material/9".into(),
        ..Default::default()
    };
    assert!(material_from_payload("old", 1, &old, str::to_string).is_err());
}

#[test]
fn source_references_without_cook_are_rejected_by_both_public_mappers() {
    for program in [
        MaterialProgramSource::Xsl {
            path: "shaders/material.xsl".into(),
        },
        MaterialProgramSource::Wgsl {
            interface: Default::default(),
            path: "shaders/material.wgsl".into(),
        },
    ] {
        let payload = MaterialPayload {
            program: Some(program),
            ..Default::default()
        };
        payload.validate().unwrap();
        assert!(material_from_payload("source", 1, &payload, str::to_string).is_err());
        assert!(material_from_payload_with_compiled_program(
            "source",
            1,
            &payload,
            str::to_string,
            None
        )
        .is_err());
    }
}

#[test]
fn inline_author_graph_is_only_normalized_by_convenience_mapper_without_mutating_source() {
    use xor_asset::{
        MaterialGraph, MaterialGraphNode, MaterialGraphOperation as Op, MaterialGraphSurfaceOutput,
        MaterialGraphValue,
    };
    let graph = Arc::new(MaterialGraph::new(
        vec![MaterialGraphNode {
            id: 1,
            operation: Op::Constant {
                value: MaterialGraphValue::Scalar(0.4),
            },
        }],
        MaterialGraphSurfaceOutput {
            roughness: Some(1),
            ..Default::default()
        },
    ));
    let payload = MaterialPayload {
        graph: Some(MaterialGraphOverride::Graph(graph.clone())),
        ..Default::default()
    };
    payload.validate().unwrap();
    let compiled = xor_asset::compile_material_program(
        &MaterialProgramArtifact::Graph {
            graph: graph.clone(),
        },
        "source-graph.xmt",
    )
    .unwrap();
    assert!(material_from_payload_with_compiled_program(
        "graph",
        1,
        &payload,
        str::to_string,
        None
    )
    .is_err());
    assert!(material_from_payload_with_compiled_program(
        "graph",
        1,
        &payload,
        str::to_string,
        Some(compiled.clone())
    )
    .is_err());
    let ImportedRenderMaterial::Material(mapped) =
        material_from_payload("graph", 1, &payload, str::to_string).unwrap()
    else {
        panic!()
    };
    let program = mapped.surface_program().unwrap();
    assert_eq!(program.digest(), compiled.digest());
    assert!(Arc::ptr_eq(
        program.as_graph().unwrap().author_graph(),
        &graph
    ));
    assert!(payload.artifact.is_none());
    assert!(
        matches!(&payload.graph, Some(MaterialGraphOverride::Graph(source)) if Arc::ptr_eq(source, &graph))
    );
}
