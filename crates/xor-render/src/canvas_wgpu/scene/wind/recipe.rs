//! 同recipe保实例批；时间不是作者/几何身份，不按每株生成隐含phase。
use crate::{canvas_scene::CanvasWindParameters, canvas_wgpu::CanvasRenderError};
#[derive(Clone, Copy, Debug)]
pub(in crate::canvas_wgpu::scene) struct WindRecipe {
    pub parameters: CanvasWindParameters,
    pub direction: [f32; 3],
    pub key: [u32; 7],
}
impl WindRecipe {
    pub fn new(p: CanvasWindParameters) -> Result<Self, CanvasRenderError> {
        p.validate()
            .map_err(|_| super::invalid("风配方必须有限且振幅/高度/频率/方向合法"))?;
        let x = f64::from(p.direction[0]);
        let z = f64::from(p.direction[1]);
        let scale = x.abs().max(z.abs());
        let length = ((x / scale).powi(2) + (z / scale).powi(2)).sqrt();
        let direction = [
            ((x / scale) / length) as f32,
            0.,
            ((z / scale) / length) as f32,
        ];
        let key = [
            p.direction[0],
            p.direction[1],
            p.amplitude,
            p.root_height,
            p.bend_height,
            p.frequency_hz,
            p.phase_radians,
        ]
        .map(f32::to_bits);
        // 作者仍可保存所有合法finite输入；组合不能被当前GPU表示时，准入明确拒绝。
        let slope = 1.5 * f64::from(p.amplitude) / f64::from(p.bend_height);
        if !slope.is_finite() || slope > f64::from(f32::MAX) / 64. {
            return Err(super::invalid("风Jacobian超出当前有限f32工作域"));
        }
        Ok(Self {
            parameters: p,
            direction,
            key,
        })
    }
    /// 全程f64先规约；不计算seconds*frequency这个可能溢出的乘积。
    pub fn phase_sin(self, seconds: f64) -> Result<f32, CanvasRenderError> {
        if !seconds.is_finite() || seconds < 0. {
            return Err(super::invalid("共同宿主风时间必须非负有限"));
        }
        let frequency = f64::from(self.parameters.frequency_hz);
        let cycle = if frequency == 0. {
            0.
        } else {
            seconds.rem_euclid(1. / frequency) * frequency
        };
        let tau = std::f64::consts::TAU;
        let phase = (cycle * tau + f64::from(self.parameters.phase_radians).rem_euclid(tau))
            .rem_euclid(tau);
        Ok(phase.sin() as f32)
    }
    pub fn uniform(self, current: f32, previous: Option<f32>) -> super::abi::WindUniform {
        let p = self.parameters;
        super::abi::WindUniform {
            direction_amplitude: [self.direction[0], 0., self.direction[2], p.amplitude],
            bend: [
                p.root_height,
                p.bend_height,
                current,
                previous.unwrap_or(0.),
            ],
            state: [u32::from(p.enabled), u32::from(previous.is_some()), 0, 0],
            reserved: [0.; 4],
        }
    }
    pub fn error_scale(self) -> f32 {
        let x = 1.
            + 1.5 * f64::from(self.parameters.amplitude) / f64::from(self.parameters.bend_height);
        // 外向一ULP，保证LOD门绝不继承未变形误差。
        (x as f32).next_up()
    }
}
