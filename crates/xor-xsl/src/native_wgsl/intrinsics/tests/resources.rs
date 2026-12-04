//! 各槽/操作经公开Native入口及真实重解析类型，不能只检查stub文本。
use super::*;
use NativeWgslTextureOperation as Op;
#[test]
fn all_75_imports_have_exact_operation_spans_types_and_query_costs() {
    for slot in SLOTS {
        let n = slot.ordinal();
        for operation in operation::OPERATIONS {
            let call = match operation {
                Op::SampleGrad => format!(
                    "r.roughness=xsl_sample_{n}(i,vec2<f32>(0.0),vec2<f32>(0.0),vec2<f32>(0.0),1u).x;"
                ),
                Op::SampleLod => {
                    format!("r.roughness=xsl_sample_lod_{n}(i,vec2<f32>(0.0),1.5,1u).x;")
                }
                Op::LoadChecked => format!(
                    "let loaded=xsl_load_checked_{n}(vec2<i32>(-1),-1);r.roughness=select(0.0,loaded.value.x,loaded.valid);"
                ),
                Op::Size => format!("r.roughness=f32(xsl_texture_size_{n}(-1).x);"),
                Op::Levels => format!("r.roughness=f32(xsl_texture_levels_{n}());"),
            };
            let program = compile(
                &material(&call),
                "resource-import.wgsl",
                &Default::default(),
            )
            .unwrap();
            let emitted = program.emission().unwrap();
            let [import] = emitted.imports.as_slice() else {
                panic!("只应保留实际被调导入");
            };
            assert_eq!((import.slot, import.operation), (slot, operation));
            assert_eq!(program.reflection().texture_mask, 1 << n);
            assert_eq!(program.reflection().default_uv_mask, 0);
            assert_eq!(
                program.reflection().static_sample_expressions,
                usize::from(!matches!(operation, Op::Size | Op::Levels))
            );
            let parsed = compiler::parse(&emitted.source).unwrap();
            let (handle, function) = parsed
                .functions
                .iter()
                .find(|(_, f)| f.name.as_ref() == Some(&import.name))
                .unwrap();
            assert_eq!(
                parsed.functions.get_span(handle).to_range().unwrap(),
                import.range
            );
            let ty = function.result.as_ref().unwrap().ty;
            if operation == Op::LoadChecked {
                assert_eq!(
                    parsed.types[ty].name.as_ref(),
                    Some(&emitted.exports.texture_load_result)
                );
                let TypeInner::Struct { members, .. } = &parsed.types[ty].inner else {
                    panic!("真实结果必须是Struct");
                };
                assert_eq!(members.len(), 2);
                for (index, name) in emitted.exports.texture_load_fields.iter().enumerate() {
                    assert_eq!(members[index].name.as_ref(), Some(name));
                }
            } else {
                let (kind, width) = match operation {
                    Op::Size => (ScalarKind::Uint, 2),
                    Op::Levels => (ScalarKind::Uint, 1),
                    _ => (ScalarKind::Float, 4),
                };
                match parsed.types[ty].inner {
                    TypeInner::Scalar(scalar) => {
                        assert_eq!((scalar.kind, scalar.width, width), (kind, 4, 1))
                    }
                    TypeInner::Vector { size, scalar } => {
                        assert_eq!((scalar.kind, scalar.width, size as u32), (kind, 4, width))
                    }
                    _ => panic!("结果真实类型不匹配"),
                }
            }
        }
    }
}
#[test]
fn resource_identity_is_canonical_and_unused_helpers_do_not_claim_lookups() {
    for op in operation::OPERATIONS {
        let prefix = operation::prefix(op);
        assert_eq!(
            operation(&format!("{prefix}0")),
            Some((Slot::BaseColor, op))
        );
        for suffix in ["00", "15", "-1", "0_", "0x0"] {
            assert_eq!(operation(&format!("{prefix}{suffix}")), None);
        }
    }
    let source = format!(
        "fn unused()->XorTextureLoad{{return xsl_load_checked_14(vec2<i32>(0),0);}}\n{}",
        material("r.roughness=p.roughness;")
    );
    let program = compile(&source, "dead-resource.wgsl", &Default::default()).unwrap();
    assert_eq!(program.reflection().texture_mask, 0);
    assert_eq!(program.reflection().static_sample_expressions, 0);
    assert!(program.emission().unwrap().imports.is_empty());
}
