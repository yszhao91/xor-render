//! 动态顶点图资源采用实际配对票据和范围；账本局部身份不跨域伪比较。
mod access;
pub(super) use access::extend as extend_for_screen_ao;
mod api;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SkinningGraphLedger {
    Geometry,
    SceneTable,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkinningGraphBuffer {
    pub allocation_id: u64,
    pub logical_bytes: u64,
    pub ledger: SkinningGraphLedger,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkinningGraphPage {
    pub slot: u32,
    pub rest: SkinningGraphBuffer,
    pub vertices: SkinningGraphBuffer,
    pub positions: SkinningGraphBuffer,
    pub previous: Option<SkinningGraphBuffer>,
    pub seed: Option<[SkinningGraphBuffer; 2]>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkinningGraphJob {
    pub page: u32,
    pub rows: SkinningGraphBuffer,
    pub palette: SkinningGraphBuffer,
    pub params: SkinningGraphBuffer,
    /// None不导入额外资源；Some是真正几何账本的不可变差值银行。
    pub morph: Option<SkinningGraphBuffer>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SkinningGraphLayout {
    pages: Vec<SkinningGraphPage>,
    jobs: Vec<SkinningGraphJob>,
}
