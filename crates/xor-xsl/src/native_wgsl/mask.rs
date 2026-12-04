//! 同源独立Mask根仅消费真实UV0；主材质及其资源不进入遮罩调用闭包。
use super::{diagnostic::NativeWgslDiagnosticKind as Kind, *};
use naga::{Handle, Scalar, ScalarKind, TypeInner, VectorSize};
use sha2::{Digest, Sha256};

pub(super) fn compile(
    module: &naga::Module,
    info: &naga::valid::ModuleInfo,
    material: Handle<naga::Function>,
    digest: [u8; 32],
    source: &str,
    filename: &str,
    options: &NativeWgslOptions,
) -> Result<Option<NativeWgslMask>, NativeWgslDiagnostic> {
    let Some((mask, function)) = module
        .functions
        .iter()
        .find(|(_, function)| function.name.as_deref() == Some("material_mask"))
    else {
        return Ok(None);
    };
    let fail = |kind, span: naga::Span, message: &str| {
        NativeWgslDiagnostic::at(
            source,
            filename,
            span.to_range().map_or(0, |range| range.start),
            kind,
            message,
        )
    };
    let root_span = module.functions.get_span(mask);
    let float = Scalar {
        kind: ScalarKind::Float,
        width: 4,
    };
    if function.arguments.len() != 1
        || function.arguments[0].binding.is_some()
        || module.types[function.arguments[0].ty].inner
            != (TypeInner::Vector {
                size: VectorSize::Bi,
                scalar: float,
            })
        || function.result.as_ref().is_none_or(|result| {
            result.binding.is_some() || module.types[result.ty].inner != TypeInner::Scalar(float)
        })
    {
        return Err(fail(
            Kind::Signature,
            root_span,
            "作者遮罩要求fn material_mask(uv:vec2<f32>)->f32",
        ));
    }
    let reachable = intrinsics::reachable(module, mask);
    if reachable.contains(&material) || intrinsics::reachable(module, material).contains(&mask) {
        return Err(fail(
            Kind::Signature,
            root_span,
            "material与material_mask是独立作者根，不能互相调用",
        ));
    }
    if intrinsics::identify(module, mask)
        .iter()
        .any(|import| import.used_by_material)
        || parameter_imports::identify(module, mask, &options.interface)
            .iter()
            .any(|import| import.used_by_material)
    {
        return Err(fail(
            Kind::Resource,
            root_span,
            "作者遮罩首域不读取纹理或命名参数导入",
        ));
    }
    let surface_types = surface_types(module);
    for handle in reachable {
        let function = &module.functions[handle];
        for (expression, value) in function.expressions.iter() {
            let forbidden = match value {
                naga::Expression::GlobalVariable(_)
                | naga::Expression::Override(_)
                | naga::Expression::Derivative { .. }
                | naga::Expression::ImageSample { .. }
                | naga::Expression::ImageLoad { .. }
                | naga::Expression::ImageQuery { .. } => true,
                _ => matches!(
                    &info[handle][expression].ty,
                    naga::proc::TypeResolution::Handle(ty) if surface_types.contains(ty)
                ),
            };
            if forbidden {
                return Err(fail(
                    Kind::Resource,
                    function.expressions.get_span(expression),
                    "作者遮罩首域仅支持UV0和纯数学，不读取帧/资源或构造表面上下文",
                ));
            }
        }
    }
    if info[mask].may_kill
        || !info[mask]
            .available_stages
            .contains(naga::valid::ShaderStages::FRAGMENT)
    {
        return Err(fail(
            Kind::Stage,
            root_span,
            "独立遮罩必须可在Fragment调用且不能discard",
        ));
    }
    let uses_uv0 = function.expressions.iter().any(|(handle, value)| {
        matches!(value, naga::Expression::FunctionArgument(0)) && info[mask][handle].ref_count != 0
    });
    let extracted = crate::shader_module::link::extract(module, mask)
        .map_err(|error| fail(Kind::Emission, root_span, &error.to_string()))?;
    compiler::validate(&extracted).map_err(|error| {
        fail(
            Kind::Validation,
            root_span,
            &diagnostic::cause_chain(error.as_inner()),
        )
    })?;
    let root = extracted
        .functions
        .iter()
        .find(|(_, function)| function.name.as_deref() == Some("material_mask"))
        .map(|(handle, _)| handle)
        .ok_or_else(|| fail(Kind::Emission, root_span, "独立遮罩根提取后身份丢失"))?;
    // 主材质和遮罩可同时嵌入一个Host，两个命名空间也须保持互不冲突。
    let mut identity = Sha256::new();
    identity.update(b"xor-native-mask-uv0/1\0");
    identity.update(digest);
    let emission = emission::emit_mask(
        extracted,
        root,
        identity.finalize().into(),
        &options.interface,
    )
    .map_err(|message| fail(Kind::Emission, root_span, &message))?;
    if emission.source.len()
        > options
            .limits
            .max_emitted_bytes
            .min(budget::MAX_EMITTED_BYTES)
    {
        return Err(fail(
            Kind::Budget,
            root_span,
            "作者遮罩portable发射源码超额",
        ));
    }
    if !emission.imports.is_empty() || !emission.parameter_imports.is_empty() {
        return Err(fail(
            Kind::Resource,
            root_span,
            "独立遮罩发射仍有未链接的资源导入",
        ));
    }
    Ok(Some(NativeWgslMask {
        source: emission.source,
        function: emission.exports.material,
        uses_uv0,
    }))
}

/// 类型Arena按依赖顺序存储，单次投影禁止的表面上下文及含它的作者聚合类型。
fn surface_types(module: &naga::Module) -> std::collections::BTreeSet<Handle<naga::Type>> {
    let mut result = std::collections::BTreeSet::new();
    for (handle, ty) in module.types.iter() {
        let direct = matches!(
            ty.name.as_deref(),
            Some("XorSurfaceInput" | "XorMaterialParameters" | "XorSurface" | "XorTextureLoad")
        );
        let contained = match &ty.inner {
            TypeInner::Struct { members, .. } => {
                members.iter().any(|member| result.contains(&member.ty))
            }
            TypeInner::Array { base, .. }
            | TypeInner::Pointer { base, .. }
            | TypeInner::BindingArray { base, .. } => result.contains(base),
            _ => false,
        };
        if direct || contained {
            result.insert(handle);
        }
    }
    result
}

#[cfg(test)]
mod tests;
