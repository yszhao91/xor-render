//! 仅VERTEX静态Uniform；原顶点72B/实例144B/Scene640B。
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(in crate::canvas_wgpu::scene) struct WindUniform {
    pub direction_amplitude: [f32; 4],
    pub bend: [f32; 4],
    pub state: [u32; 4],
    pub reserved: [f32; 4],
}
impl WindUniform {
    pub const BYTES: u64 = 64;
}
