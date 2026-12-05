//! 固定相机Reverse-Z：近1远0；主图、边线、共享表面与M1共用。
use super::super::super::targets::DEPTH_FORMAT;

/// 相机深度清为远端0；不能用于独立标准光空间Shadow。
pub(in crate::canvas_wgpu::scene) const CAMERA_DEPTH_CLEAR: f32 = 0.0;

/// 相机表面/边线的深度状态；透明与边线只测不写，非三角拓扑也保持bias为0。
pub(in crate::canvas_wgpu::scene) fn camera_depth_state(write: bool) -> wgpu::DepthStencilState {
    wgpu::DepthStencilState {
        format: DEPTH_FORMAT,
        depth_write_enabled: Some(write),
        depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
        stencil: wgpu::StencilState::default(),
        bias: wgpu::DepthBiasState::default(),
    }
}
