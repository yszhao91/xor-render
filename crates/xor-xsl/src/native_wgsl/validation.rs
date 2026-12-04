//! 验证真实IR合同，不通过文本入口检查或禁用uniformity接纳非法阶段。
use super::{diagnostic::NativeWgslDiagnosticKind as Kind, *};
use naga::{AddressSpace, ImageClass, ImageDimension, ScalarKind, TypeInner};

pub(super) fn contract(
    module: &naga::Module,
    source: &str,
    filename: &str,
    options: &NativeWgslOptions,
) -> Result<naga::Handle<naga::Function>, NativeWgslDiagnostic> {
    let fail = |kind, message, span: naga::Span| {
        NativeWgslDiagnostic::at(
            source,
            filename,
            span.to_range().map_or(0, |range| range.start),
            kind,
            message,
        )
    };
    if !module.entry_points.is_empty() {
        return Err(fail(
            Kind::Stage,
            "作者只能提供material函数，不能替换引擎阶段入口",
            naga::Span::UNDEFINED,
        ));
    }
    if !module.diagnostic_filters.is_empty() {
        return Err(fail(
            Kind::Validation,
            "作者模块不能覆盖编译器的诊断与uniformity规则",
            module
                .diagnostic_filters
                .iter()
                .next()
                .map_or(naga::Span::UNDEFINED, |(handle, _)| {
                    module.diagnostic_filters.get_span(handle)
                }),
        ));
    }
    let mut bindings = std::collections::BTreeSet::new();
    for r in &options.resources {
        if !bindings.insert((r.group, r.binding)) {
            return Err(fail(
                Kind::Resource,
                "资源授权group/binding重复",
                naga::Span::UNDEFINED,
            ));
        }
    }
    let mut declared_bindings = std::collections::BTreeSet::new();
    for (handle, global) in module.global_variables.iter() {
        let span = module.global_variables.get_span(handle);
        let kind = match (global.space, &module.types[global.ty].inner) {
            (
                AddressSpace::Handle,
                TypeInner::Image {
                    dim: ImageDimension::D2,
                    arrayed: false,
                    class:
                        ImageClass::Sampled {
                            kind: ScalarKind::Float,
                            multi: false,
                        },
                },
            ) => NativeWgslResourceKind::Texture2dFloat,
            (AddressSpace::Handle, TypeInner::Sampler { comparison: false }) => {
                NativeWgslResourceKind::Sampler
            }
            _ => {
                return Err(fail(
                    Kind::Resource,
                    "首域不支持Uniform/Storage/Workgroup/Private或其它资源类型",
                    span,
                ));
            }
        };
        let Some(binding) = &global.binding else {
            return Err(fail(
                Kind::Resource,
                "原生资源必须具有明确group/binding",
                span,
            ));
        };
        if !declared_bindings.insert((binding.group, binding.binding)) {
            return Err(fail(
                Kind::Resource,
                "模块资源声明的group/binding重复",
                span,
            ));
        }
        if !options
            .resources
            .iter()
            .any(|r| r.group == binding.group && r.binding == binding.binding && r.kind == kind)
        {
            return Err(fail(
                Kind::Resource,
                "原生资源未获同类型group/binding授权",
                span,
            ));
        }
    }
    if let Some((handle, _)) = module
        .overrides
        .iter()
        .find(|(_, o)| o.init.is_none() || o.id.is_some())
    {
        return Err(fail(
            Kind::Resource,
            "首域override必须有默认值且不占用全局@id",
            module.overrides.get_span(handle),
        ));
    }
    let Some((material, function)) = module
        .functions
        .iter()
        .find(|(_, f)| f.name.as_deref() == Some("material"))
    else {
        return Err(fail(
            Kind::Signature,
            "缺少原生material函数",
            naga::Span::UNDEFINED,
        ));
    };
    let named = |name| {
        module
            .types
            .iter()
            .find(|(_, t)| t.name.as_deref() == Some(name))
            .map(|(h, _)| h)
    };
    if function.arguments.len() != 2
        || Some(function.arguments[0].ty) != named("XorSurfaceInput")
        || Some(function.arguments[1].ty) != named("XorMaterialParameters")
        || function.arguments.iter().any(|a| a.binding.is_some())
        || function.result.as_ref().map(|r| r.ty) != named("XorSurface")
        || function
            .result
            .as_ref()
            .is_some_and(|r| r.binding.is_some())
    {
        return Err(fail(
            Kind::Signature,
            "要求fn material(input:XorSurfaceInput, parameters:XorMaterialParameters)->XorSurface",
            module.functions.get_span(material),
        ));
    }
    // 导数按共同IR一致性检查准入；Renderer必须以静态程序变体保持调用上下文一致。
    Ok(material)
}

pub(super) fn fragment(
    module: &naga::Module,
    info: &naga::valid::ModuleInfo,
    material: naga::Handle<naga::Function>,
    source: &str,
    filename: &str,
) -> Result<(), NativeWgslDiagnostic> {
    let invalid_stage = !info[material]
        .available_stages
        .contains(naga::valid::ShaderStages::FRAGMENT);
    let killing = module.functions.iter().find(|(h, _)| info[*h].may_kill);
    if invalid_stage || killing.is_some() {
        let handle = killing.map_or(material, |(handle, _)| handle);
        return Err(NativeWgslDiagnostic::at(
            source,
            filename,
            module
                .functions
                .get_span(handle)
                .to_range()
                .map_or(0, |range| range.start),
            Kind::Stage,
            "原生表面函数必须可在Fragment调用且不能discard；覆盖率仍归统一材质Owner",
        ));
    }
    Ok(())
}
