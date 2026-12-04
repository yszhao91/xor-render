//! 已验证库的真实函数根提取；沿唯一DerivedModule重映射，不制造阶段入口。
use super::*;
use naga_oil::derive::DerivedModule;

/// 调用方须先验证原IR，再按自身语言能力复验结果；此处保持共同链接前置条件。
pub(crate) fn extract(
    module: &naga::Module,
    root: naga::Handle<naga::Function>,
) -> Result<naga::Module> {
    qualify(module)?;
    if !module.entry_points.is_empty() {
        return Err(fail(Kind::Stage, "独立库根提取不接受阶段入口"));
    }
    module
        .functions
        .try_get(root)
        .map_err(|_| fail(Kind::Reflection, "独立库根不属于已验证来源"))?;
    if module
        .functions
        .iter()
        .any(|(_, function)| function.name.is_none())
    {
        return Err(fail(Kind::Reflection, "库提取要求真实函数声明名称"));
    }
    let mut derived = DerivedModule::default();
    derived.set_shader_source(module, 0);
    derived.map_function_handle(&root);
    Ok(derived.into_module_with_entrypoints())
}
