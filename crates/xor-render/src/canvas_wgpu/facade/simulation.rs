//! 原Host唯一时间输入，供XSL、风动与GPU模拟共用；不推动作者场景修订。
use crate::canvas_wgpu::{CanvasRenderError, WgpuCanvasRenderer};
impl WgpuCanvasRenderer {
    /// 注入原Host模拟时间；Editing使用零、Paused保持原值，Renderer不累计墙钟。
    pub fn set_simulation_time_seconds(&mut self, seconds: f64) -> Result<(), CanvasRenderError> {
        validate(seconds)?;
        self.simulation_time_seconds = seconds;
        Ok(())
    }
}

/// 所有GPU消费者共用f32秒；在改动宿主状态之前拒绝溢出，不夹值或生成另一时钟。
fn validate(seconds: f64) -> Result<(), CanvasRenderError> {
    if !seconds.is_finite() || seconds < 0.0 || !(seconds as f32).is_finite() {
        return Err(CanvasRenderError::InvalidSimulationTime);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simulation_time_rejects_invalid_or_unrepresentable_shader_seconds() {
        for seconds in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0, f64::MAX] {
            assert_eq!(
                validate(seconds),
                Err(CanvasRenderError::InvalidSimulationTime)
            );
        }
        for seconds in [0.0, 0.25, 86_400.0, f64::from(f32::MAX)] {
            assert!(validate(seconds).is_ok());
        }
    }
}
