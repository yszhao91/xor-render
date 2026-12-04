//! 后端私有访问值；root映射为生产FrameGraph值，类型不持任何GPU句柄。
use crate::AccessMode;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::canvas_wgpu::scene::environment) enum AccessRole {
    Panorama,
    SourceCube,
    ProjectionRadiance,
    ProjectionDirections,
    Diffuse,
    Prefilter,
    Dfg,
    RecipeParameters,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::canvas_wgpu::scene::environment) enum InitializationProof {
    CompletedPrefix,
    EarlierInBatch,
    MappedAtCreation,
}

/// Texture坐标为texel；slab使用mip0/faceNone，origin.x为原动态字节偏移，extent.x=64。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::canvas_wgpu::scene::environment) struct ResourceAccess {
    pub role: AccessRole,
    pub recipe_index: Option<usize>,
    pub mip: u32,
    pub face: Option<u32>,
    pub origin: [u32; 2],
    pub extent: [u32; 2],
    pub mode: AccessMode,
    pub initialized_by: Option<InitializationProof>,
}

#[derive(Clone, Debug)]
pub(in crate::canvas_wgpu::scene::environment) struct BatchAccessPlan {
    pub accesses: Vec<ResourceAccess>,
}
