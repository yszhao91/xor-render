//! 所有输入经唯一重映射与 redirect。保原 Surface 双边入口。
use super::{source::SourceTable, *};
use naga_oil::{derive::DerivedModule, redirect::Redirector};
use std::collections::{BTreeMap, BTreeSet, HashSet};

pub(crate) fn link(request: LinkRequest<'_>) -> Result<naga::Module> {
    link_with_sources(request, &[]).map(|(module, _)| module)
}

pub(crate) fn link_with_sources<'a>(
    request: LinkRequest<'a>,
    extra: &[AdditionalSource<'a>],
) -> Result<(naga::Module, usize)> {
    admission::request(&request, extra)?;
    let sources = SourceTable::new(request.sources, extra)?;
    let mut authors = std::iter::once(request.left)
        .chain(extra.iter().map(|source| source.module))
        .cloned()
        .collect::<Vec<_>>();
    names::isolate(&mut authors, request.right, request.shared_types)?;
    let mut roots = request.roots.iter().copied().collect::<BTreeSet<_>>();
    for binding in request.bindings {
        roots.extend([binding.import, binding.implementation]);
    }
    let mut derived = DerivedModule::default();
    let mut mapped = BTreeMap::new();
    let consumer_offset = sources.offset(Side::Right);
    // 共享 ABI 由 Host 先提供 canonical Span，随后所有作者先于消费者导入。
    derived.set_shader_source(request.right, consumer_offset);
    let shared = request
        .shared_types
        .iter()
        .map(|pair| derived.import_type(&pair.right))
        .collect::<Vec<_>>();
    for (index, module) in authors.iter().enumerate() {
        let side = Side::author(index);
        derived.set_shader_source(module, sources.offset(side));
        if index == 0 {
            for (pair, expected) in request.shared_types.iter().zip(&shared) {
                if derived.import_type(&pair.left) != *expected {
                    return Err(fail(
                        Kind::Stage,
                        "共享ABI必须intern为同一完整类型handle，不能仅同名或同形猜配",
                    ));
                }
            }
        }
        import(&mut derived, side, &roots, &mut mapped);
    }
    derived.set_shader_source(request.right, consumer_offset);
    import(&mut derived, Side::Right, &roots, &mut mapped);
    let combined = derived.into_module_with_entrypoints();
    admission::checked(&combined, &request, &sources)?;
    let mut pairs = Vec::new();
    for binding in request.bindings {
        let import = *mapped
            .get(&binding.import)
            .ok_or_else(|| fail(Kind::Reflection, "导入映射缺失"))?;
        let implementation = *mapped
            .get(&binding.implementation)
            .ok_or_else(|| fail(Kind::Reflection, "实现映射缺失"))?;
        signature(&combined, import, implementation).map_err(|error| {
            sources.diagnostic(
                combined.functions.get_span(import),
                error.kind,
                format!(
                    "{}：{}",
                    sources.label(binding.implementation.side),
                    error.message
                ),
            )
        })?;
        let name = |handle: naga::Handle<naga::Function>| {
            combined.functions[handle]
                .name
                .clone()
                .ok_or_else(|| fail(Kind::Reflection, "真实链接函数缺少隔离身份"))
        };
        pairs.push((name(import)?, name(implementation)?));
    }
    let mut redirect = Redirector::new(combined);
    for (import, implementation) in &pairs {
        redirect
            .redirect_function(import, implementation, &HashSet::new())
            .map_err(|error| fail(Kind::Reflection, error.to_string()))?;
    }
    let mut linked = redirect
        .into_module()
        .map_err(|error| fail(Kind::Reflection, error.to_string()))?;
    admission::checked(&linked, &request, &sources)?;
    naga::compact::compact(&mut linked, naga::compact::KeepUnused::No);
    admission::checked(&linked, &request, &sources)?;
    if pairs.iter().any(|(name, _)| {
        linked
            .functions
            .iter()
            .any(|(_, function)| function.name.as_ref() == Some(name))
    }) {
        return Err(fail(
            Kind::Reflection,
            "链接后仍有可达导入桩，禁止把占位结果送GPU",
        ));
    }
    Ok((linked, consumer_offset))
}

fn import(
    derived: &mut DerivedModule<'_>,
    side: Side,
    roots: &BTreeSet<FunctionRef>,
    mapped: &mut BTreeMap<FunctionRef, naga::Handle<naga::Function>>,
) {
    for root in roots.iter().filter(|root| root.side == side) {
        let handle = derived.map_function_handle(&root.handle);
        mapped.insert(*root, handle);
    }
}

fn signature(
    module: &naga::Module,
    a: naga::Handle<naga::Function>,
    b: naga::Handle<naga::Function>,
) -> Result<()> {
    let (a, b) = (&module.functions[a], &module.functions[b]);
    if a.arguments.len() != b.arguments.len()
        || a.arguments
            .iter()
            .zip(&b.arguments)
            .any(|(a, b)| a.ty != b.ty || a.binding != b.binding)
        || a.result.as_ref().map(|r| (&r.ty, &r.binding))
            != b.result.as_ref().map(|r| (&r.ty, &r.binding))
    {
        return Err(fail(Kind::Stage, "导入与实现完整签名/arity不匹配"));
    }
    Ok(())
}
