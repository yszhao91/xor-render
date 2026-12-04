//! 真实句柄只在已经验证的输入 IR 中有效，Stage owner 保持在消费者。
use super::*;
use crate::shader_module::{ShaderModuleLimits, ShaderModuleTarget};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Side {
    Left,
    Extra(usize),
    Right,
}
impl Side {
    pub(crate) fn author(index: usize) -> Self {
        match index {
            0 => Self::Left,
            offset => Self::Extra(offset - 1),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct FunctionRef {
    pub side: Side,
    pub handle: naga::Handle<naga::Function>,
}
#[derive(Clone, Copy)]
pub(crate) struct FunctionBind {
    pub import: FunctionRef,
    pub implementation: FunctionRef,
}
#[derive(Clone, Copy)]
pub(crate) struct TypeBind {
    pub left: naga::Handle<naga::Type>,
    pub right: naga::Handle<naga::Type>,
}
/// 多库输入沿同一个冷重映射事务；每个库有独立的真实词法来源。
#[derive(Clone, Copy)]
pub(crate) struct AdditionalSource<'a> {
    pub module: &'a naga::Module,
    pub source: SourceMap<'a>,
}

/// 原二侧请求继续表达 Surface 共享类型，由 Right 唯一提供入口。
pub(crate) struct LinkRequest<'a> {
    pub left: &'a naga::Module,
    pub right: &'a naga::Module,
    pub sources: [SourceMap<'a>; 2],
    pub roots: &'a [FunctionRef],
    pub bindings: &'a [FunctionBind],
    pub shared_types: &'a [TypeBind],
    pub target: ShaderModuleTarget,
    pub limits: ShaderModuleLimits,
}
impl<'a> LinkRequest<'a> {
    pub(super) fn module(
        &self,
        side: Side,
        extra: &[AdditionalSource<'a>],
    ) -> Option<&'a naga::Module> {
        match side {
            Side::Left => Some(self.left),
            Side::Right => Some(self.right),
            Side::Extra(index) => extra.get(index).map(|source| source.module),
        }
    }
}
