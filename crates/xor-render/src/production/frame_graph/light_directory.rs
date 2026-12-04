//! 唯一局部灯账本的实际Buffer身份与分段；不是另一份相机/灯来源目录。
pub(super) mod access;
mod api;
mod validation;

/// 同一lighting预算域内的实际分配；跨域数字id不可互相比较。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalLightGraphBuffer {
    pub allocation_id: u64,
    pub capacity_bytes: u64,
}
/// 同一实际Buffer内已验证的字节足迹，不将range伪称独立分配。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalLightGraphRange {
    pub offset: u64,
    pub bytes: u64,
}
/// 真实Count/Scan/Scatter输入输出；全旧位集保留用于整簇Dense回退。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalLightDirectoryGraphRanges {
    pub bitmap: LocalLightGraphRange,
    pub headers: LocalLightGraphRange,
    pub word_ids: LocalLightGraphRange,
    pub scratch: LocalLightGraphBuffer,
    pub static_uniform: LocalLightGraphBuffer,
}
/// 本帧获准有效视图及配对实际票据描述；灯表允许跨view共享同分配。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalLightDirectoryGraphView {
    pub output_slot: u32,
    pub extent: [u32; 2],
    pub words: u32,
    pub depth_slices: u32,
    pub lights: LocalLightGraphBuffer,
    pub mask: LocalLightGraphBuffer,
    pub params: LocalLightGraphBuffer,
    pub directory: Option<LocalLightDirectoryGraphRanges>,
}
/// 默认为Disabled；包含旧bitmap视图可描述真实资源但不会凭配置创造新Pass。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LocalLightDirectoryGraphLayout {
    views: Vec<LocalLightDirectoryGraphView>,
}
