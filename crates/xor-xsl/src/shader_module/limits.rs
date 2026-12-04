//! 编译形状准入，不表示GPU执行成本；额度不参与相同合法程序的语义摘要。

pub(super) const MAX_SOURCE_BYTES: usize = 65_536;
pub(super) const MAX_IR_ITEMS: usize = 262_144;
pub(super) const MAX_ENTRY_POINTS: usize = 64;
pub(super) const MAX_RESOURCES: usize = 1_024;

/// 编译调用者可收紧的有界额度；Host资源、Dispatch和设备限制仍由原运行时准入。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShaderModuleLimits {
    pub max_source_bytes: usize,
    pub max_ir_items: usize,
    pub max_entry_points: usize,
    pub max_resources: usize,
}
impl Default for ShaderModuleLimits {
    fn default() -> Self {
        Self {
            max_source_bytes: MAX_SOURCE_BYTES,
            max_ir_items: MAX_IR_ITEMS,
            max_entry_points: MAX_ENTRY_POINTS,
            max_resources: MAX_RESOURCES,
        }
    }
}

/// 作者源与writer派生源码分别受同一调用额度约束。
pub(super) fn check_source(source: &str, limits: &ShaderModuleLimits) -> Result<(), &'static str> {
    if source.len() > limits.max_source_bytes.min(MAX_SOURCE_BYTES) {
        Err("通用WGSL作者或派生源码超过编译额度")
    } else {
        Ok(())
    }
}

/// 解析和特化共用同一IR/目录额度核，不把设备执行额度混进语言编译器。
pub(super) fn check_module(
    module: &naga::Module,
    limits: &ShaderModuleLimits,
) -> Result<usize, &'static str> {
    let items = super::ir::ir_items(module);
    let resources = module
        .global_variables
        .iter()
        .filter(|(_, g)| g.binding.is_some())
        .count();
    if items > limits.max_ir_items.min(MAX_IR_ITEMS)
        || module.entry_points.len() > limits.max_entry_points.min(MAX_ENTRY_POINTS)
        || resources > limits.max_resources.min(MAX_RESOURCES)
    {
        Err("通用WGSL实际IR、入口或资源目录超过编译额度")
    } else {
        Ok(items)
    }
}
