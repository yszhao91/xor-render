//! 共享屏幕附件的真实分配目录；请求、访问和解析合同属于同一生产图。
pub(super) mod access;
mod api;
#[cfg(test)]
mod count_tests;
#[cfg(test)]
mod domain_tests;
#[cfg(test)]
mod tests;
mod validation;

#[cfg(test)]
use crate::canvas::CanvasAuxiliaryOutputs;
use crate::canvas::PhysicalCanvasRect;
pub(super) use access::{attach, validate_postconditions};

mod types;
pub use types::*;

/// 完成纯校验后的目录；共享atlas按真实allocation去重，不重复计费。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AuxiliaryGraphLayout {
    views: Vec<AuxiliaryGraphView>,
    source_ids: Option<AuxiliaryGraphBuffer>,
    accesses: Vec<AuxiliaryGraphAccess>,
    /// 仅由实际附件计划设置，表示同帧AO的源深度就是主相机原生深度。
    pub(crate) shared_main_depth: bool,
    /// 两张 RGBA32F 的真实租约编号及逻辑字节数，按固定光和间接光排列。
    pub(crate) split_light: Option<[(u64, u64); 2]>,
    /// 可见像素延迟着色额外保存的基色和光学数据。同帧读写，禁止与遮蔽纹理别名。
    pub(crate) deferred_material: Option<[(u64, u64); 2]>,
}
