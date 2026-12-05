//! 两个assigned-HDR的实际Copy/原recipe子资源与Ready读取；不存后端裸句柄。
mod access;
pub(in crate::production::frame_graph) use access::extend as extend_existing;
#[cfg(any(feature = "wgpu-backend", test))]
mod api;
mod validation;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReflectionProbeGraphFormat {
    Rgba16Float,
    Rgba32Float,
    Uniform,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ReflectionProbeGraphResource {
    pub allocation_id: u64,
    pub logical_bytes: u64,
    pub extent: [u32; 2],
    pub layers: u32,
    pub mip_count: u32,
    pub format: ReflectionProbeGraphFormat,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ReflectionProbeGraphAccess {
    pub resource: ReflectionProbeGraphResource,
    pub access: super::EnvironmentGraphAccess,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ReflectionProbeGraphLayout {
    pub writes: Vec<ReflectionProbeGraphResource>,
    pub cook: Vec<ReflectionProbeGraphAccess>,
    pub samples: Vec<ReflectionProbeGraphResource>,
}
