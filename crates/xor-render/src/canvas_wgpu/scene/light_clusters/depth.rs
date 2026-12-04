//! 深度候选的唯一CPU参数合同；Compute和FS共享相同字节及切片WGSL。
use bytemuck::{Pod, Zeroable};

use super::{ClusterError, ClusterPlan, plan::DEPTH_SLICES};

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(in crate::canvas_wgpu::scene) struct DepthParams {
    pub(in crate::canvas_wgpu::scene) eye: [f32; 4],
    pub(in crate::canvas_wgpu::scene) forward: [f32; 4],
    /// camera near/far与scale/bias；不是NDC或灯体自适应域。
    pub(in crate::canvas_wgpu::scene) slice: [f32; 4],
    /// sliceCount、Z起始word、mode（1log、2linear）、保留。
    pub(in crate::canvas_wgpu::scene) grid: [u32; 4],
}

impl DepthParams {
    /// 使用与实际相机一致的眼点/单位前向、near/far及计划中的Z起始word创建完整参数。
    pub(in crate::canvas_wgpu::scene) fn new(
        eye: [f32; 3],
        forward: [f32; 3],
        near: f32,
        far: f32,
        orthographic: bool,
        z_first_word: u32,
    ) -> Result<Self, ClusterError> {
        let mode = if orthographic { 2 } else { 1 };
        let (scale, bias) = coefficients(near, far, mode)?;
        let result = Self {
            eye: [eye[0], eye[1], eye[2], 0.0],
            forward: [forward[0], forward[1], forward[2], 0.0],
            slice: [near, far, scale, bias],
            grid: [DEPTH_SLICES, z_first_word, mode, 0],
        };
        result.validate_fields()?;
        Ok(result)
    }

    pub(super) fn validate(&self, plan: ClusterPlan) -> Result<(), ClusterError> {
        self.validate_fields()?;
        if self.grid[0] != plan.z_slices || self.grid[1] != plan.z_first_word {
            return Err(ClusterError::InvalidDepth);
        }
        Ok(())
    }

    fn validate_fields(&self) -> Result<(), ClusterError> {
        let unit_squared: f64 = self.forward[..3]
            .iter()
            .map(|v| f64::from(*v).powi(2))
            .sum();
        if self.eye.iter().any(|v| !v.is_finite() || v.abs() > 1.0e12)
            || self.forward.iter().any(|v| !v.is_finite())
            || !(0.999..=1.001).contains(&unit_squared)
            || self.grid[0] != DEPTH_SLICES
            || !matches!(self.grid[2], 1 | 2)
            || self.grid[3] != 0
        {
            return Err(ClusterError::InvalidDepth);
        }
        let (scale, bias) = coefficients(self.slice[0], self.slice[1], self.grid[2])?;
        if self.slice[2] != scale || self.slice[3] != bias {
            return Err(ClusterError::InvalidDepth);
        }
        Ok(())
    }
}

fn coefficients(near: f32, far: f32, mode: u32) -> Result<(f32, f32), ClusterError> {
    if !near.is_finite() || !far.is_finite() || near < 1.0e-6 || far <= near || far > 1.0e12 {
        return Err(ClusterError::InvalidDepth);
    }
    let near = f64::from(near);
    let far = f64::from(far);
    let (scale, bias) = if mode == 1 {
        // log差而非far/near，避免有效极端比例中的中间除法溢出。
        let scale = f64::from(DEPTH_SLICES) / (far.log2() - near.log2());
        (scale, -near.log2() * scale)
    } else {
        let scale = f64::from(DEPTH_SLICES) / (far - near);
        (scale, -near * scale)
    };
    let result = (scale as f32, bias as f32);
    if !result.0.is_finite() || !result.1.is_finite() || result.0 <= 0.0 {
        return Err(ClusterError::InvalidDepth);
    }
    Ok(result)
}
