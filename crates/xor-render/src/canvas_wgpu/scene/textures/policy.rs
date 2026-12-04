//! 驻留层与编码独立；一个纯计划同时冻结两政策，不扩大参数表。
use crate::production::{MaterialTextureEncodingPolicy, MaterialTextureResidencyPolicy};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(in crate::canvas_wgpu) struct TexturePolicies {
    pub(in crate::canvas_wgpu) residency: MaterialTextureResidencyPolicy,
    pub(in crate::canvas_wgpu) encoding: MaterialTextureEncodingPolicy,
    /// 只由获准的新SpecularAa模式开启；旧模式不创建统计资源。
    pub(in crate::canvas_wgpu) normal_statistics: bool,
}
impl TexturePolicies {
    #[cfg(test)]
    pub(super) fn rgba8(residency: MaterialTextureResidencyPolicy) -> Self {
        Self {
            residency,
            encoding: MaterialTextureEncodingPolicy::Rgba8,
            normal_statistics: false,
        }
    }
}
