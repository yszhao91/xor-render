//! 保留 WGSL 位重组目标的形状，宽值按原同形位转换统一到 u32。
use super::*;

pub(super) fn lower<'source>(
    ctx: &mut ExpressionContext<'source, '_, '_>,
    value: Handle<ir::Expression>,
    ty: Handle<ir::Type>,
    span: Span,
) -> Result<'source, Handle<ir::Expression>> {
    let shape = |inner: &ir::TypeInner| match *inner {
        ir::TypeInner::Scalar(scalar) => Some((1u8, scalar)),
        ir::TypeInner::Vector { size, scalar } => Some((size as u8, scalar)),
        _ => None,
    };
    let source = shape(resolve_inner!(ctx, value));
    let target = shape(&ctx.module.types[ty].inner);
    let bad_cast = |ctx: &ExpressionContext<'source, '_, '_>| {
        Box::new(Error::BadTypeCast {
            from_type: ctx.type_resolution_to_string(&ctx.typifier()[value]),
            span,
            to_type: ctx.type_to_string(ty),
        })
    };
    let (Some((source_size, source_scalar)), Some((target_size, target_scalar))) = (source, target)
    else {
        return Err(bad_cast(ctx));
    };
    use ir::Scalar as S;
    let is_wide = |s| matches!(s, S::U32 | S::I32 | S::F32);
    if source == target && (is_wide(source_scalar) || source_scalar == S::F16) {
        return Ok(value);
    }
    let cast = |expr, kind| ir::Expression::As {
        expr,
        kind,
        convert: None,
    };
    let math = |fun, arg| ir::Expression::Math {
        fun,
        arg,
        arg1: None,
        arg2: None,
        arg3: None,
    };
    if target_scalar == S::F16 && is_wide(source_scalar) {
        if source_size > 2 || target_size != source_size * 2 {
            return Err(bad_cast(ctx));
        }
        let arg = if source_scalar == S::U32 {
            value
        } else {
            ctx.append_expression(cast(value, ir::ScalarKind::Uint), span)?
        };
        return ctx.append_expression(math(ir::MathFunction::BitcastToF16, arg), span);
    }
    if source_scalar == S::F16 && is_wide(target_scalar) {
        if target_size > 2 || source_size != target_size * 2 {
            return Err(bad_cast(ctx));
        }
        let expr = ctx.append_expression(math(ir::MathFunction::BitcastFromF16, value), span)?;
        if target_scalar == S::U32 {
            return Ok(expr);
        }
        return ctx.append_expression(cast(expr, target_scalar.kind), span);
    }
    if source_scalar == S::F16
        || target_scalar == S::F16
        || (source_scalar.width == 4 && target_scalar.width == 4 && source_size != target_size)
    {
        return Err(bad_cast(ctx));
    }
    ctx.append_expression(cast(value, target_scalar.kind), span)
}
