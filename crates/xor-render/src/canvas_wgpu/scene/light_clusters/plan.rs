//! 灯候选目录在分配前完成设备、整数、分派与视图预算预检。
pub(in crate::canvas_wgpu::scene) const TILE_SIZE: u32 = 32;
/// 初始最坏工作量合同，限制全屏密集灯的覆盖写；不表示GPU时间保证或成熟性能门槛。
pub(in crate::canvas_wgpu::scene) const MAX_TILE_ATOMIC_WRITES: u64 = 64 * 1024 * 1024;
pub(in crate::canvas_wgpu::scene) const PARAM_BYTES: u64 = 160;
pub(in crate::canvas_wgpu::scene) const DEPTH_SLICES: u32 = 32;
const LIGHT_BYTES: u64 = 64;
const WORKGROUP_SIZE: u32 = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::canvas_wgpu::scene) enum ClusterError {
    Unsupported,
    InvalidView,
    InvalidProjection,
    InvalidDepth,
    Capacity,
    Budget,
    WorkBudget,
    LightBufferTooSmall,
}

/// 每个视图的完整候选容量；没有每 tile 灯数截断，位图保持稳定源索引。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::canvas_wgpu::scene) struct ClusterPlan {
    pub(in crate::canvas_wgpu::scene) width: u32,
    pub(in crate::canvas_wgpu::scene) height: u32,
    pub(in crate::canvas_wgpu::scene) tiles_x: u32,
    pub(in crate::canvas_wgpu::scene) tiles_y: u32,
    pub(in crate::canvas_wgpu::scene) words: u32,
    pub(in crate::canvas_wgpu::scene) z_slices: u32,
    pub(in crate::canvas_wgpu::scene) z_first_word: u32,
    pub(in crate::canvas_wgpu::scene) light_count: u32,
    pub(in crate::canvas_wgpu::scene) mask_bytes: u64,
    pub(in crate::canvas_wgpu::scene) resident_bytes: u64,
    pub(in crate::canvas_wgpu::scene) worst_case_writes: u64,
    pub(in crate::canvas_wgpu::scene) dispatch: [u32; 2],
    pub(in crate::canvas_wgpu::scene) directory: Option<super::directory::DirectoryLayout>,
}

/// 主图额外占用两个 Fragment Storage；现有材质表另占一个。
pub(in crate::canvas_wgpu::scene) fn supported(device: &wgpu::Device) -> bool {
    limits_supported(&device.limits()) && device.adapter_info().backend != wgpu::Backend::Gl
}

fn limits_supported(limits: &wgpu::Limits) -> bool {
    limits.max_storage_buffers_per_shader_stage >= 3
        && limits.max_bindings_per_bind_group >= 7
        && limits.max_compute_invocations_per_workgroup >= WORKGROUP_SIZE
        && limits.max_compute_workgroup_size_x >= WORKGROUP_SIZE
        && limits.max_compute_workgroups_per_dimension > 0
        && limits.max_bind_groups >= 3
        && limits.max_uniform_buffers_per_shader_stage >= 1
        && limits.max_storage_buffer_binding_size >= LIGHT_BYTES
        && limits.max_buffer_size >= PARAM_BYTES
        && limits.max_uniform_buffer_binding_size
            >= PARAM_BYTES.max(super::super::SCENE_PARAMS_SIZE)
}

impl ClusterPlan {
    /// budget 只计该视图目录和参数；共享灯表与同时存活旧版本由调用层共同计入。
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn new(
        limits: &wgpu::Limits,
        width: u32,
        height: u32,
        light_count: u32,
        budget: u64,
    ) -> Result<Self, ClusterError> {
        Self::new_depth(limits, width, height, light_count, budget, false)
    }

    /// 深度目录追加到XY位集尾部；mode关闭时保留原候选布局，参数ABI统一160B。
    pub(in crate::canvas_wgpu::scene) fn new_depth(
        limits: &wgpu::Limits,
        width: u32,
        height: u32,
        light_count: u32,
        budget: u64,
        enabled: bool,
    ) -> Result<Self, ClusterError> {
        if !limits_supported(limits) {
            return Err(ClusterError::Unsupported);
        }
        if width == 0 || height == 0 {
            return Err(ClusterError::InvalidView);
        }
        let tiles_x = width.div_ceil(TILE_SIZE);
        let tiles_y = height.div_ceil(TILE_SIZE);
        let words = light_count.div_ceil(32);
        let tile_count = u64::from(tiles_x) * u64::from(tiles_y);
        let z_slices = if enabled { DEPTH_SLICES } else { 0 };
        let z_first_word = tile_count
            .checked_mul(u64::from(words))
            .ok_or(ClusterError::Capacity)?;
        let elements = tile_count
            .checked_add(u64::from(z_slices))
            .and_then(|value| value.checked_mul(u64::from(words)))
            .ok_or(ClusterError::Capacity)?;
        // WGSL 地址和源索引均为 u32；二维分派尾部也必须可线性化。
        if elements > u64::from(u32::MAX) {
            return Err(ClusterError::Capacity);
        }
        let mask_bytes = (elements * 4).max(4);
        let light_bytes = (u64::from(light_count) * LIGHT_BYTES).max(LIGHT_BYTES);
        let max_binding = limits.max_storage_buffer_binding_size;
        if mask_bytes > max_binding
            || light_bytes > max_binding
            || mask_bytes > limits.max_buffer_size
            || light_bytes > limits.max_buffer_size
            || PARAM_BYTES > limits.max_buffer_size
        {
            return Err(ClusterError::Capacity);
        }
        let worst_case_writes = tile_count
            .checked_add(u64::from(z_slices))
            .and_then(|cells| cells.checked_mul(u64::from(light_count)))
            .ok_or(ClusterError::Capacity)?;
        if worst_case_writes > MAX_TILE_ATOMIC_WRITES {
            return Err(ClusterError::WorkBudget);
        }
        let resident_bytes = mask_bytes + PARAM_BYTES;
        if resident_bytes > budget {
            return Err(ClusterError::Budget);
        }
        let groups = light_count.div_ceil(WORKGROUP_SIZE);
        let max_dispatch = limits.max_compute_workgroups_per_dimension;
        let dispatch_x = groups.min(max_dispatch);
        let dispatch_y = if groups == 0 {
            0
        } else {
            groups.div_ceil(dispatch_x)
        };
        let invocations = u64::from(dispatch_x) * u64::from(dispatch_y) * u64::from(WORKGROUP_SIZE);
        if dispatch_y > max_dispatch || invocations > u64::from(u32::MAX) {
            return Err(ClusterError::Capacity);
        }
        Ok(Self {
            width,
            height,
            tiles_x,
            tiles_y,
            words,
            z_slices,
            z_first_word: z_first_word as u32,
            light_count,
            mask_bytes,
            resident_bytes,
            worst_case_writes,
            dispatch: [dispatch_x, dispatch_y],
            directory: None,
        })
    }
}
