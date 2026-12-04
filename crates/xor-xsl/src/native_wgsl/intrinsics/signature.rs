//! 共同导入合同按真实Naga类型核验；结果Struct不能用同形作者类型冒充。
use super::*;
use crate::MaterialParameterType as ValueType;
use naga::VectorSize;

fn value(module: &naga::Module, ty: Handle<naga::Type>, expected: ValueType) -> bool {
    super::super::parameter_imports::value_type(module, ty, expected)
}
fn signed_coordinate(module: &naga::Module, ty: Handle<naga::Type>) -> bool {
    matches!(
        module.types[ty].inner,
        TypeInner::Vector {
            size: VectorSize::Bi,
            scalar: naga::Scalar {
                kind: ScalarKind::Sint,
                width: 4
            }
        }
    )
}
pub(in crate::native_wgsl) fn load_result(module: &naga::Module, ty: Handle<naga::Type>) -> bool {
    let TypeInner::Struct { members, .. } = &module.types[ty].inner else {
        return false;
    };
    members.len() == 2
        && value(module, members[0].ty, ValueType::Vec4)
        && value(module, members[1].ty, ValueType::Bool)
}
fn arguments(
    module: &naga::Module,
    args: &[naga::FunctionArgument],
    op: NativeWgslTextureOperation,
) -> bool {
    use NativeWgslTextureOperation as Op;
    let expected = match op {
        Op::SampleGrad => 5,
        Op::SampleLod => 4,
        Op::LoadChecked => 2,
        Op::Size => 1,
        Op::Levels => 0,
    };
    if args.len() != expected || args.iter().any(|arg| arg.binding.is_some()) {
        return false;
    }
    match op {
        Op::SampleGrad | Op::SampleLod => {
            module.types[args[0].ty].name.as_deref() == Some("XorSurfaceInput")
                && value(module, args[1].ty, ValueType::Vec2)
                && match op {
                    Op::SampleGrad => {
                        value(module, args[2].ty, ValueType::Vec2)
                            && value(module, args[3].ty, ValueType::Vec2)
                            && value(module, args[4].ty, ValueType::U32)
                    }
                    _ => {
                        value(module, args[2].ty, ValueType::F32)
                            && value(module, args[3].ty, ValueType::U32)
                    }
                }
        }
        Op::LoadChecked => {
            signed_coordinate(module, args[0].ty) && value(module, args[1].ty, ValueType::I32)
        }
        Op::Size => value(module, args[0].ty, ValueType::I32),
        Op::Levels => true,
    }
}
pub(in crate::native_wgsl) fn validate(
    module: &naga::Module,
    author_bytes: usize,
) -> Result<(), String> {
    use NativeWgslTextureOperation as Op;
    for (handle, function) in module.functions.iter() {
        if function.name.as_deref().is_some_and(|name| {
            operation::OPERATIONS
                .into_iter()
                .any(|op| name.starts_with(operation::prefix(op)))
        }) && module
            .functions
            .get_span(handle)
            .to_range()
            .is_none_or(|range| range.start <= author_bytes)
        {
            return Err("纹理语义导入不能由作者提供实现".into());
        }
    }
    for slot in SLOTS {
        for op in operation::OPERATIONS {
            let name = operation::symbol(slot, op);
            let (_, function) = module
                .functions
                .iter()
                .find(|(_, f)| f.name.as_deref() == Some(&name))
                .ok_or_else(|| format!("缺少宿主语义导入{name}"))?;
            let result = function.result.as_ref().is_some_and(|result| {
                result.binding.is_none()
                    && match op {
                        Op::SampleGrad | Op::SampleLod => value(module, result.ty, ValueType::Vec4),
                        Op::LoadChecked => {
                            module.types[result.ty].name.as_deref() == Some("XorTextureLoad")
                                && load_result(module, result.ty)
                        }
                        Op::Size => matches!(
                            module.types[result.ty].inner,
                            TypeInner::Vector {
                                size: VectorSize::Bi,
                                scalar: naga::Scalar {
                                    kind: ScalarKind::Uint,
                                    width: 4
                                }
                            }
                        ),
                        Op::Levels => value(module, result.ty, ValueType::U32),
                    }
            });
            if !arguments(module, &function.arguments, op) || !result {
                return Err(format!("{name}的宿主语义签名不匹配"));
            }
        }
    }
    Ok(())
}
