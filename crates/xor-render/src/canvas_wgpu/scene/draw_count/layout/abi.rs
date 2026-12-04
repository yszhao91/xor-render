//! 唯一112B/16B整数ABI；GPU初始化与Shader必须直接消费这些同型冷行。
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(in crate::canvas_wgpu::scene) struct DrawCountParams {
    /// [M,R,2B,view_slot]，没有camera/mask，也不改变producer的全局first_instance。
    pub(in crate::canvas_wgpu::scene) counts: [u32; 4],
    pub(in crate::canvas_wgpu::scene) levels: [[u32; 4]; 6],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(in crate::canvas_wgpu::scene) struct DrawCountScanStage {
    /// [level,0,0,0]；Classify/Scatter共用level0，Scan按实际层级取行。
    pub(in crate::canvas_wgpu::scene) counts: [u32; 4],
}
