//! Charlie的真实分派和Ready读取目录；由同EnvironmentState票据生成。
mod access;
#[cfg(feature = "wgpu-backend")]
mod api;
mod validation;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SheenGraphTexture {
    pub allocation_id: u64,
    pub logical_bytes: u64,
    pub extent: [u32; 2],
    pub layers: u32,
    pub mip_count: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SheenGraphBuffer {
    pub allocation_id: u64,
    pub logical_bytes: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SheenGraphRecipeKind {
    Cube,
    #[cfg(feature = "wgpu-backend")]
    Energy,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SheenGraphRecipe {
    pub kind: SheenGraphRecipeKind,
    pub mip: u32,
    pub face: u32,
    pub origin: [u32; 2],
    pub groups: [u32; 3],
    pub parameter_offset: u32,
    pub evaluations: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SheenGraphCook {
    pub source: Option<SheenGraphTexture>,
    pub cube: Option<SheenGraphTexture>,
    pub energy: SheenGraphTexture,
    pub parameters: SheenGraphBuffer,
    pub recipes: Vec<SheenGraphRecipe>,
}
/// 未完成候选不进入samples；无消费者不伪造黑纹理资源。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SheenGraphLayout {
    pub cook: Option<SheenGraphCook>,
    pub samples: Option<[SheenGraphTexture; 2]>,
}
pub(super) use access::extend;
