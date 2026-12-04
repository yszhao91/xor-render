//! 独立标准光空间Shadow：clear1/LessEqual与既有receiver/PCF合同保持一致。
use super::super::super::targets::DEPTH_FORMAT;

/// Single保留原constant/slope偏移，CSM仅沿原receiver texel bias而不增加Raster偏移。
pub(super) fn shadow_depth_state(cascades: bool, bias: i32) -> wgpu::DepthStencilState {
    wgpu::DepthStencilState {
        format: DEPTH_FORMAT,
        depth_write_enabled: Some(true),
        depth_compare: Some(wgpu::CompareFunction::LessEqual),
        stencil: wgpu::StencilState::default(),
        bias: wgpu::DepthBiasState {
            constant: if cascades { 0 } else { bias },
            slope_scale: if cascades { 0.0 } else { 2.0 },
            clamp: 0.0,
        },
    }
}
