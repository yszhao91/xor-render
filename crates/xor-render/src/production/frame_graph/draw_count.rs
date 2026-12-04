//! 物理绘制压缩的实际资源目录；输入Args与原producer共用同一图资源。
mod access;
mod api;
#[cfg(test)]
mod tests;
mod validation;

pub(super) use access::{attach, import};

/// 实际Args生产域；不以requested开关推导producer或GPU结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawCountGraphSource {
    Visibility,
    MeshLod,
}

/// 图内语义用途须与实际Buffer创建usage吻合。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawCountGraphUsage {
    Storage,
    StorageIndirect,
    Uniform,
}

/// 一个已获准的实际allocation描述；票据与GPU句柄仍由producer拥有。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrawCountGraphBuffer {
    pub allocation_id: u64,
    pub logical_bytes: u64,
    pub usage: DrawCountGraphUsage,
}

/// 七角色固定次序为Entry/Run/Scratch/Packed/Count/Params/Stage。
/// 无实际活跃视图时使用完全空默认值，不导入未执行的Count依赖。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DrawCountGraphLayout {
    pub source: Option<DrawCountGraphSource>,
    pub source_args: Option<DrawCountGraphBuffer>,
    pub buffers: Vec<DrawCountGraphBuffer>,
    pub active_view_mask: u32,
    pub entries: u32,
    pub runs: u32,
    pub source_bins: u32,
    pub maximum_commands: u32,
    pub params_stride: u64,
    pub stage_stride: u64,
}

impl DrawCountGraphLayout {
    /// 有真实producer和非空压缩目录时，才存在实际Compute和HDR间接读取。
    pub fn enabled(&self) -> bool {
        self.source.is_some()
    }
}
