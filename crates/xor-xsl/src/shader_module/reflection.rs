//! 反射直接使用共同Naga结果；不重新解析源码猜绑定或从一个entry推断整个Module。
mod atomic;
mod entries;
mod overrides;
mod resources;
mod sampling;
use super::types::*;

pub(super) fn reflect(
    module: &naga::Module,
    info: &naga::valid::ModuleInfo,
    ir_items: usize,
    layouts: &super::layout::LayoutTable,
) -> Result<ShaderModuleReflection, String> {
    let resources = resources::reflect(module, info)?;
    let atomic = atomic::entries(module, info)?;
    Ok(ShaderModuleReflection {
        entries: entries::reflect(module, info, &resources.handles, &atomic, layouts)?,
        resources: resources.values,
        overrides: overrides::reflect(module)?,
        ir_items,
    })
}

pub(super) fn scalar_kind(kind: naga::ScalarKind) -> ShaderScalarKind {
    match kind {
        naga::ScalarKind::Bool => ShaderScalarKind::Bool,
        naga::ScalarKind::Sint => ShaderScalarKind::Sint,
        naga::ScalarKind::Uint => ShaderScalarKind::Uint,
        naga::ScalarKind::Float => ShaderScalarKind::Float,
        naga::ScalarKind::AbstractInt => ShaderScalarKind::AbstractInt,
        naga::ScalarKind::AbstractFloat => ShaderScalarKind::AbstractFloat,
    }
}
