//! 只有完整宿主ABI2输入才有逐字段资格；普通作者参数及未知类型始终按varying处理。
use super::*;
use naga::{ScalarKind, TypeInner, VectorSize};

pub(super) fn surface_input(module: &Module, ty: Handle<naga::Type>) -> Value {
    let definition = &module.types[ty];
    let TypeInner::Struct { members, .. } = &definition.inner else {
        return Value::scalar(true);
    };
    // 数字表示f32向量宽度，0为f32标量，1为bool。顺序必须与真实ABI原件一致。
    let expected = [
        ("uv0", 2),
        ("uv1", 2),
        ("uv0_dx", 2),
        ("uv0_dy", 2),
        ("uv1_dx", 2),
        ("uv1_dy", 2),
        ("world_position", 3),
        ("world_position_dx", 3),
        ("world_position_dy", 3),
        ("normal_world", 3),
        ("tangent_world", 4),
        ("time_seconds", 0),
        ("camera_position", 3),
        ("camera_forward", 3),
        ("orthographic", 1),
        ("fragment_position", 2),
        ("viewport_origin", 2),
        ("viewport_size", 2),
    ];
    if definition.name.as_deref() != Some("XorSurfaceInput")
        || members.len() != expected.len()
        || members.iter().zip(expected).any(|(member, (name, shape))| {
            member.name.as_deref() != Some(name)
                || !field_type(&module.types[member.ty].inner, shape)
        })
    {
        return Value::scalar(true);
    }
    let mut result = Value::scalar(true);
    // 原11项和fragment_position仍为varying；不能因同一个输入struct含uniform字段而整体放松。
    for index in [11, 12, 13, 14, 16, 17] {
        result.fields.insert(index, Value::scalar(false));
    }
    result
}

fn field_type(ty: &TypeInner, shape: u32) -> bool {
    match ty {
        TypeInner::Scalar(s) => match shape {
            0 => s.kind == ScalarKind::Float && s.width == 4,
            1 => s.kind == ScalarKind::Bool && s.width == 1,
            _ => false,
        },
        TypeInner::Vector { size, scalar } => {
            scalar.kind == ScalarKind::Float
                && scalar.width == 4
                && matches!(
                    (shape, size),
                    (2, VectorSize::Bi) | (3, VectorSize::Tri) | (4, VectorSize::Quad)
                )
        }
        _ => false,
    }
}
