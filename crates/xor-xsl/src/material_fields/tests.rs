//! 独立固定oracle验证raw/effective差异、真实ABI和原Graph连线算法。
use crate::*;
use naga::{ScalarKind, TypeInner};

#[test]
fn catalog_keeps_distinct_raw_and_effective_types_and_fixed_optical_positions() {
    let base = material_field("base_color").unwrap();
    assert_eq!(
        base.parameter.unwrap().value_type,
        MaterialParameterType::Vec4
    );
    assert_eq!(
        base.surface.unwrap().location.value_type,
        MaterialParameterType::Vec3
    );
    assert!(material_field("named_parameters").is_none());
    assert_eq!(MaterialGraphOutput::ALL.len(), 9);
    for (name, param_index, surface_index, bit, ty) in [
        ("specular_factor", 8, 6, 64, MaterialParameterType::F32),
        ("specular_color", 9, 7, 128, MaterialParameterType::Vec3),
        ("ior", 10, 8, 256, MaterialParameterType::F32),
    ] {
        let field = material_field(name).unwrap();
        assert_eq!(
            field.parameter,
            Some(MaterialFieldLocation {
                index: param_index,
                value_type: ty
            })
        );
        let surface = field.surface.unwrap();
        assert_eq!(
            surface.location,
            MaterialFieldLocation {
                index: surface_index,
                value_type: ty
            }
        );
        assert_eq!(surface.connected_bit(), bit);
        assert!(std::ptr::eq(surface.field.descriptor(), field));
    }
}
#[test]
fn actual_naga_abi4_has_input18_parameters11_and_surface10_with_real_exports() {
    let source = "fn material(i:XorSurfaceInput,p:XorMaterialParameters)->XorSurface{var r=XorSurface();r.specular_factor=p.specular_factor;r.specular_color=p.specular_color;r.ior=p.ior;r.connected=448u;return r;}";
    let program = native_wgsl::compile(source, "optics.wgsl", &Default::default()).unwrap();
    let emitted = program.emission().unwrap();
    let parsed = naga::front::wgsl::parse_str(&emitted.source).unwrap();
    for (name, count) in [
        (&emitted.exports.input, 18),
        (&emitted.exports.parameters, 11),
        (&emitted.exports.surface, 10),
    ] {
        let (_, ty) = parsed
            .types
            .iter()
            .find(|(_, ty)| ty.name.as_ref() == Some(name))
            .unwrap();
        let TypeInner::Struct { members, .. } = &ty.inner else {
            panic!("真实类型必须为Struct");
        };
        assert_eq!(members.len(), count);
        if count == 11 {
            assert_eq!(
                members[7].name.as_ref(),
                Some(&emitted.exports.parameter_descriptor_field)
            );
            assert!(matches!(
                parsed.types[members[7].ty].inner,
                TypeInner::Vector {
                    size: naga::VectorSize::Quad,
                    scalar: naga::Scalar {
                        kind: ScalarKind::Uint,
                        width: 4
                    }
                }
            ));
        }
        if count == 10 {
            assert_eq!(
                members[9].name.as_ref(),
                Some(&emitted.exports.surface_connected)
            );
            for (index, actual_name) in emitted.exports.surface_fields.iter().enumerate() {
                assert_eq!(members[index].name.as_ref(), Some(actual_name));
            }
        }
    }
    let old = MaterialProgramArtifact::Wgsl {
        abi: "xor-native-surface/3".into(),
        source: source.into(),
        interface: Default::default(),
    };
    assert!(
        compile_material_program(&old, "old-abi.wgsl")
            .unwrap_err()
            .to_string()
            .contains("要求xor-native-surface/4")
    );
}
fn graph() -> MaterialGraph {
    MaterialGraph::new(
        vec![
            MaterialGraphNode {
                id: 10,
                operation: MaterialGraphOperation::Parameter {
                    parameter: MaterialGraphParameter::SpecularFactor,
                },
            },
            MaterialGraphNode {
                id: 20,
                operation: MaterialGraphOperation::Parameter {
                    parameter: MaterialGraphParameter::SpecularColor,
                },
            },
            MaterialGraphNode {
                id: 30,
                operation: MaterialGraphOperation::Parameter {
                    parameter: MaterialGraphParameter::Ior,
                },
            },
            MaterialGraphNode {
                id: 99,
                operation: MaterialGraphOperation::Constant {
                    value: MaterialGraphValue::Scalar(5.0),
                },
            },
        ],
        MaterialGraphSurfaceOutput {
            specular_factor: Some(10),
            specular_color: Some(20),
            ior: Some(30),
            ..Default::default()
        },
    )
}
#[test]
fn graph_new_ports_reuse_types_reachability_remap_digest_and_logical_budget() {
    let graph = graph();
    let compiled = compile_material_graph(&graph, Default::default()).unwrap();
    assert_eq!(
        compiled.instructions().len(),
        3,
        "未连接节点仍由原可达性算法删除"
    );
    for (field, parameter, ty) in [
        (
            MaterialSurfaceField::SpecularFactor,
            MaterialGraphParameter::SpecularFactor,
            MaterialGraphValueType::Scalar,
        ),
        (
            MaterialSurfaceField::SpecularColor,
            MaterialGraphParameter::SpecularColor,
            MaterialGraphValueType::Vec3,
        ),
        (
            MaterialSurfaceField::Ior,
            MaterialGraphParameter::Ior,
            MaterialGraphValueType::Scalar,
        ),
    ] {
        let instruction =
            &compiled.instructions()[compiled.outputs().node(field).unwrap() as usize];
        assert_eq!(
            instruction.operation,
            MaterialGraphOperation::Parameter { parameter }
        );
        assert_eq!(instruction.value_type, ty);
    }
    let restored: MaterialGraph =
        serde_json::from_slice(&serde_json::to_vec(&graph).unwrap()).unwrap();
    assert_eq!(
        compile_material_graph(&restored, Default::default())
            .unwrap()
            .digest(),
        compiled.digest()
    );
    assert!(compiled.logical_bytes() >= std::mem::size_of::<CompiledMaterialGraph>() as u64);
    let mut bad = graph.clone();
    bad.outputs.specular_color = Some(10);
    assert!(
        compile_material_graph(&bad, Default::default())
            .unwrap_err()
            .to_string()
            .contains("类型不匹配")
    );
    bad = graph.clone();
    bad.outputs.ior = Some(777);
    assert!(compile_material_graph(&bad, Default::default()).is_err());
}
#[test]
fn graph_edit_is_atomic_and_unconnected_new_fields_preserve_existing_wire() {
    let mut target = Some(MaterialGraphOverride::Graph(std::sync::Arc::new(graph())));
    let original = target.clone();
    let bad = MaterialGraphEdit::SetOutput {
        output: MaterialGraphOutput::SpecularColor,
        source: Some(10),
    };
    assert!(bad.apply_to(&mut target).is_err());
    assert_eq!(target, original);
    MaterialGraphEdit::SetOutput {
        output: MaterialGraphOutput::Ior,
        source: None,
    }
    .apply_to(&mut target)
    .unwrap();
    let Some(MaterialGraphOverride::Graph(next)) = target else {
        panic!("保留原Graph作者");
    };
    assert_eq!(next.outputs.ior, None);
    assert_eq!(next.outputs.specular_factor, Some(10));
    assert_eq!(
        serde_json::to_string(&MaterialGraphSurfaceOutput::default()).unwrap(),
        r#"{"base_color":null,"metallic":null,"roughness":null,"emissive":null,"occlusion":null}"#
    );
}
