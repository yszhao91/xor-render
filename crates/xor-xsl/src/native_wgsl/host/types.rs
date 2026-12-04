//! 纯函数签名/绑定配方，不持第二份程序、IR或实例资源。
use crate::{
    MaterialGraphTextureSlot, MaterialParameterType,
    native_wgsl::{NativeWgslExports, NativeWgslTextureOperation},
};
/// 槽与操作是作者语义身份，name仅为可信Host中必须唯一解析的真实函数名。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceHostTextureBinding {
    pub slot: MaterialGraphTextureSlot,
    pub operation: NativeWgslTextureOperation,
    pub name: String,
}
/// 外名/type和规范槽分开；不把dense slot当作者身份。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceHostParameterBinding {
    pub parameter_name: String,
    pub slot: u32,
    pub value_type: MaterialParameterType,
    pub name: String,
}
/// 所有条目须对应同一程序真实可达导入，不允许未解析的零桩或重复绑定。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceHostBindings {
    pub material_bridge: String,
    pub textures: Vec<SurfaceHostTextureBinding>,
    pub parameters: Vec<SurfaceHostParameterBinding>,
}
/// 规范ABI目录与可信桥；这里从不包含作者发射代码或writer字节范围。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceHostInterface {
    pub exports: NativeWgslExports,
    pub bridge_source: String,
    pub bindings: SurfaceHostBindings,
}
/// 冷Host联合源码与IR形状政策；不表示RSS、驱动物理内存或执行时间。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SurfaceHostLimits {
    /// 作者原文与最终可信Host文本联合额度，沿既有1MiB上界，仅可收紧。
    pub max_source_bytes: usize,
    pub max_ir_items: usize,
    pub max_entry_points: usize,
    pub max_resources: usize,
}
impl Default for SurfaceHostLimits {
    fn default() -> Self {
        let core = crate::shader_module::ShaderModuleLimits::default();
        Self {
            max_source_bytes: super::super::budget::MAX_EMITTED_BYTES,
            max_ir_items: core.max_ir_items,
            max_entry_points: core.max_entry_points,
            max_resources: core.max_resources,
        }
    }
}
impl SurfaceHostLimits {
    pub(super) fn quota(self) -> crate::shader_module::ShaderModuleLimits {
        let max = crate::shader_module::ShaderModuleLimits::default();
        crate::shader_module::ShaderModuleLimits {
            max_source_bytes: self
                .max_source_bytes
                .min(super::super::budget::MAX_EMITTED_BYTES),
            max_ir_items: self.max_ir_items.min(max.max_ir_items),
            max_entry_points: self.max_entry_points.min(max.max_entry_points),
            max_resources: self.max_resources.min(max.max_resources),
        }
    }
}
