//! 地址、全部scan层和分派均在GPU创建前checked；失败只关闭优化，不能截断候选。
use super::{PARAM_BYTES, WORKGROUP};
use crate::canvas_wgpu::scene::light_clusters::{ClusterError, ClusterPlan};

const MAX_LEVELS: usize = 6;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::canvas_wgpu::scene) struct ScanLevel {
    pub input: u32,
    pub prefix: u32,
    pub sums: u32,
    pub count: u32,
    pub dispatch: [u32; 2],
}

/// Packed布局：原XY/Z位集、16B/cell header、有限word索引；scratch不混入Fragment域。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::canvas_wgpu::scene) struct DirectoryLayout {
    pub tiles: u32,
    pub cells: u32,
    pub header_first: u32,
    pub ids_first: u32,
    pub ids_capacity: u32,
    pub sparse_limit: u32,
    pub mask_bytes: u64,
    pub scratch_bytes: u64,
    pub uniform_stride: u32,
    pub uniform_bytes: u64,
    pub dispatch: [u32; 2],
    pub levels: [ScanLevel; MAX_LEVELS],
    pub level_count: usize,
}

impl DirectoryLayout {
    /// 单word或没有Z时不用新目录；每个非空目录始终保持完整原位集以供Dense回退。
    pub fn new(limits: &wgpu::Limits, plan: ClusterPlan) -> Result<Self, ClusterError> {
        if plan.z_slices == 0 || plan.words <= 1 {
            return Err(ClusterError::Unsupported);
        }
        if limits.max_storage_buffers_per_shader_stage < 2
            || limits.max_compute_invocations_per_workgroup < WORKGROUP
            || limits.max_compute_workgroup_size_x < WORKGROUP
            || limits.max_compute_workgroup_storage_size < WORKGROUP * 4
            || limits.max_uniform_buffer_binding_size < PARAM_BYTES
            || limits.max_dynamic_uniform_buffers_per_pipeline_layout < 1
        {
            return Err(ClusterError::Unsupported);
        }
        let tiles = u64::from(plan.tiles_x) * u64::from(plan.tiles_y);
        let cells = tiles
            .checked_mul(u64::from(plan.z_slices))
            .ok_or(ClusterError::Capacity)?;
        // Scan最坏有效总和也必须可由u32表示，不能依GPU wrap后再检查。
        narrow(
            cells
                .checked_mul(u64::from(plan.words))
                .ok_or(ClusterError::Capacity)?,
        )?;
        let header = tiles
            .checked_add(u64::from(plan.z_slices))
            .and_then(|n| n.checked_mul(u64::from(plan.words)))
            .ok_or(ClusterError::Capacity)?;
        let ids = header
            .checked_add(cells.checked_mul(4).ok_or(ClusterError::Capacity)?)
            .ok_or(ClusterError::Capacity)?;
        // Q只是优化容量。没有完整空间的cell一律保原Dense集合，不写部分列表。
        let capacity = cells
            .checked_mul(u64::from(plan.words.min(4)))
            .ok_or(ClusterError::Capacity)?;
        let mask_bytes = ids
            .checked_add(capacity)
            .and_then(|n| n.checked_mul(4))
            .ok_or(ClusterError::Capacity)?;
        let mut levels = [ScanLevel::default(); MAX_LEVELS];
        let mut count = narrow(cells)?;
        let mut cursor = 0_u64;
        let mut level_count = 0;
        loop {
            if level_count == MAX_LEVELS {
                return Err(ClusterError::Capacity);
            }
            let groups = count.div_ceil(WORKGROUP);
            let prefix = cursor
                .checked_add(u64::from(count))
                .ok_or(ClusterError::Capacity)?;
            let sums = prefix
                .checked_add(u64::from(count))
                .ok_or(ClusterError::Capacity)?;
            levels[level_count] = ScanLevel {
                input: narrow(cursor)?,
                prefix: narrow(prefix)?,
                sums: narrow(sums)?,
                count,
                dispatch: dispatch(limits, groups)?,
            };
            level_count += 1;
            if groups == 1 {
                cursor = sums.checked_add(1).ok_or(ClusterError::Capacity)?;
                break;
            }
            cursor = sums;
            count = groups;
        }
        let scratch_bytes = cursor.checked_mul(4).ok_or(ClusterError::Capacity)?;
        let alignment = u64::from(limits.min_uniform_buffer_offset_alignment.max(1));
        let stride = PARAM_BYTES
            .div_ceil(alignment)
            .checked_mul(alignment)
            .ok_or(ClusterError::Capacity)?;
        let uniform_bytes = stride
            .checked_mul((2 * level_count) as u64)
            .ok_or(ClusterError::Capacity)?;
        if mask_bytes > limits.max_storage_buffer_binding_size
            || scratch_bytes > limits.max_storage_buffer_binding_size
            || [mask_bytes, scratch_bytes, uniform_bytes]
                .into_iter()
                .any(|n| n > limits.max_buffer_size)
        {
            return Err(ClusterError::Capacity);
        }
        narrow(mask_bytes / 4)?;
        narrow(uniform_bytes - stride)?;
        Ok(Self {
            tiles: narrow(tiles)?,
            cells: narrow(cells)?,
            header_first: narrow(header)?,
            ids_first: narrow(ids)?,
            ids_capacity: narrow(capacity)?,
            sparse_limit: plan.words / 2,
            mask_bytes,
            scratch_bytes,
            uniform_stride: narrow(stride)?,
            uniform_bytes,
            dispatch: dispatch(limits, narrow(cells)?.div_ceil(WORKGROUP))?,
            levels,
            level_count,
        })
    }

    pub fn added_bytes(self, baseline: ClusterPlan) -> Option<u64> {
        self.mask_bytes
            .checked_sub(baseline.mask_bytes)?
            .checked_add(self.scratch_bytes)?
            .checked_add(self.uniform_bytes)
    }
}

fn narrow(value: u64) -> Result<u32, ClusterError> {
    u32::try_from(value).map_err(|_| ClusterError::Capacity)
}
fn dispatch(limits: &wgpu::Limits, groups: u32) -> Result<[u32; 2], ClusterError> {
    let max = limits.max_compute_workgroups_per_dimension;
    if max == 0 || groups == 0 {
        return Err(ClusterError::Unsupported);
    }
    let x = groups.min(max);
    let y = groups.div_ceil(x);
    if y > max || u64::from(x) * u64::from(y) * u64::from(WORKGROUP) > u64::from(u32::MAX) {
        return Err(ClusterError::Capacity);
    }
    Ok([x, y])
}
