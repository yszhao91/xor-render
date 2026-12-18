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

    /// 满幅参考风速20 m/s。持续偏向下风，阵风占行程的38%，不超越原配方最大局部位移。
    pub(super) fn follow_weather(&mut self, velocity: [f32; 2]) {
        let [x, z] = velocity.map(f64::from);
        let speed = x.hypot(z);
        self.state[2] = 1;
        if speed == 0. {
            self.bend[2] = 0.;
            return;
        }
        self.reserved[0] = (x / speed) as f32;
        self.reserved[1] = (z / speed) as f32;
        self.bend[2] = (speed / 20.).min(1.) as f32 * (0.62 + 0.38 * self.bend[2]);
    }
}
