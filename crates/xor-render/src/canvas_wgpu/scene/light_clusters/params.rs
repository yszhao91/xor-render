//! 已验证Compute参数与实际绑定容量；生产提交只写入，不再执行可失败输入检查。
use bytemuck::{Pod, Zeroable};

use super::{ClusterError, ClusterPlan, DepthParams, PARAM_BYTES};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ClusterParams {
    view_projection: [[f32; 4]; 4],
    grid: [u32; 4],
    dispatch: [u32; 4],
    depth: DepthParams,
}

/// 只能由纯计划验证入口产生；同时绑定参数所对应的目录描述与灯表实际容量。
pub(in crate::canvas_wgpu::scene) struct ValidatedClusterParams {
    pub(super) plan: ClusterPlan,
    pub(super) light_capacity: u64,
    params: ClusterParams,
}

impl ValidatedClusterParams {
    pub(in crate::canvas_wgpu::scene) fn new(
        limits: &wgpu::Limits,
        plan: ClusterPlan,
        light_capacity: u64,
        view_projection: [[f32; 4]; 4],
        depth: Option<DepthParams>,
    ) -> Result<Self, ClusterError> {
        validate_bindings(limits, plan, light_capacity)?;
        Self::from_fields(plan, light_capacity, view_projection, depth)
    }

    // 已创建的核心GPU测试视图保留旧参数入口；生产始终先调用含Limits的new。
    pub(super) fn from_fields(
        plan: ClusterPlan,
        light_capacity: u64,
        view_projection: [[f32; 4]; 4],
        depth: Option<DepthParams>,
    ) -> Result<Self, ClusterError> {
        if !view_projection
            .iter()
            .flatten()
            .all(|value| value.is_finite() && value.abs() <= 1.0e15)
        {
            return Err(ClusterError::InvalidProjection);
        }
        let depth = match depth {
            Some(depth) => {
                depth.validate(plan)?;
                depth
            }
            None if plan.z_slices == 0 => DepthParams::zeroed(),
            None => return Err(ClusterError::InvalidDepth),
        };
        Ok(Self {
            plan,
            light_capacity,
            params: ClusterParams {
                view_projection,
                grid: [plan.tiles_x, plan.tiles_y, plan.words, plan.light_count],
                dispatch: [plan.dispatch[0], plan.width, plan.height, 0],
                depth,
            },
        })
    }

    /// 只切换已验证容量布局，camera/depth原值与本encoder保持同版。
    pub(in crate::canvas_wgpu::scene) fn with_plan(
        &self,
        limits: &wgpu::Limits,
        plan: ClusterPlan,
    ) -> Result<Self, ClusterError> {
        Self::new(
            limits,
            plan,
            self.light_capacity,
            self.params.view_projection,
            (plan.z_slices != 0).then_some(self.params.depth),
        )
    }

    pub(super) fn bytes(&self) -> &[u8] {
        bytemuck::bytes_of(&self.params)
    }
}

pub(super) fn validate_bindings(
    limits: &wgpu::Limits,
    plan: ClusterPlan,
    light_capacity: u64,
) -> Result<(), ClusterError> {
    let required = (u64::from(plan.light_count) * 64).max(64);
    if light_capacity < required {
        return Err(ClusterError::LightBufferTooSmall);
    }
    let storage_limit = limits
        .max_buffer_size
        .min(limits.max_storage_buffer_binding_size);
    if light_capacity > storage_limit
        || plan.mask_bytes > storage_limit
        // whole Storage绑定在wgpu29固定校验中要求有效长度为4B倍数。
        || !light_capacity.is_multiple_of(4)
        || !plan.mask_bytes.is_multiple_of(4)
        || PARAM_BYTES > limits.max_buffer_size
        || PARAM_BYTES > limits.max_uniform_buffer_binding_size
    {
        return Err(ClusterError::Capacity);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
