//! 纯Storage表布局与暂存计划；无GPU资源或可变业务状态。
use super::ranges;
use crate::canvas_wgpu::{
    CanvasRenderError,
    scene::resources::buffers::{BufferUploadPlan, plan_buffer_upload},
};
use bytemuck::Pod;
use std::ops::Range;

pub(in crate::canvas_wgpu::scene::gpu_scene) struct TablePlan<T> {
    pub(in crate::canvas_wgpu::scene::gpu_scene) values: Vec<T>,
    pub(in crate::canvas_wgpu::scene::gpu_scene) ranges: Vec<Range<usize>>,
    pub(in crate::canvas_wgpu::scene::gpu_scene) upload: BufferUploadPlan,
}

impl<T> TablePlan<T> {
    pub(in crate::canvas_wgpu::scene::gpu_scene) fn replacement_capacity(&self) -> Option<u64> {
        self.upload.new_capacity
    }

    /// 返回提交后的实际整 Buffer 描述容量，不能用 used 行重估保留版本。
    pub(in crate::canvas_wgpu::scene::gpu_scene) fn planned_capacity(&self, current: u64) -> u64 {
        self.upload.new_capacity.unwrap_or(current)
    }

    pub(in crate::canvas_wgpu::scene::gpu_scene) fn staging_bytes(
        &self,
    ) -> Result<u64, CanvasRenderError> {
        checked_range_bytes(&self.ranges, std::mem::size_of::<T>() as u64)
    }
}

/// 只借用 CPU 行与容量；恢复基线无需构造临时 GPU 缓冲。
pub(in crate::canvas_wgpu::scene::gpu_scene) struct TableBase<'a, T> {
    pub(in crate::canvas_wgpu::scene::gpu_scene) capacity: u64,
    pub(in crate::canvas_wgpu::scene::gpu_scene) values: &'a [T],
    pub(in crate::canvas_wgpu::scene::gpu_scene) label: &'static str,
}

impl<T: Pod + PartialEq> TableBase<'_, T> {
    pub(in crate::canvas_wgpu::scene::gpu_scene) fn initial(label: &'static str) -> Self {
        Self {
            capacity: std::mem::size_of::<T>() as u64,
            values: &[],
            label,
        }
    }

    pub(in crate::canvas_wgpu::scene::gpu_scene) fn plan(
        &self,
        limits: &wgpu::Limits,
        values: Vec<T>,
    ) -> Result<TablePlan<T>, CanvasRenderError> {
        let limit = storage_limit(limits);
        // 即使空场景没有上传，初始化时仍会创建这个最小描述容量。
        if self.capacity > limit {
            return Err(CanvasRenderError::SceneBufferCapacityExceeded {
                resource: self.label,
                required_bytes: self.capacity,
                max_bytes: limit,
            });
        }
        let upload = plan_buffer_upload(
            self.label,
            std::mem::size_of_val(values.as_slice()),
            self.capacity,
            limit,
        )?;
        let ranges = if upload.new_capacity.is_some() {
            std::iter::once(0..values.len()).collect()
        } else {
            ranges(values.iter().enumerate().filter_map(|(index, value)| {
                (self.values.get(index) != Some(value)).then_some(index)
            }))
        };
        Ok(TablePlan {
            values,
            ranges,
            upload,
        })
    }
}

/// wgpu29 Storage whole-binding 的有效字节数必须4B对齐；不能直接夹紧到奇数设备上限。
pub(in crate::canvas_wgpu::scene::gpu_scene) fn storage_limit(limits: &wgpu::Limits) -> u64 {
    let limit = limits
        .max_buffer_size
        .min(limits.max_storage_buffer_binding_size);
    limit / 4 * 4
}

/// 每次实际非空写入含八字节对齐余量；所有乘加先检查，不能绕回小额准入。
pub(in crate::canvas_wgpu::scene::gpu_scene) fn checked_range_bytes(
    ranges: &[Range<usize>],
    stride: u64,
) -> Result<u64, CanvasRenderError> {
    let overflow = || CanvasRenderError::SceneBufferCapacityExceeded {
        resource: "场景上传暂存算术",
        required_bytes: u64::MAX,
        max_bytes: u64::MAX - 1,
    };
    ranges.iter().try_fold(0_u64, |sum, range| {
        if range.is_empty() {
            return Ok(sum);
        }
        let count = u64::try_from(range.len()).map_err(|_| overflow())?;
        let bytes = count
            .checked_mul(stride)
            .and_then(|n| n.checked_add(8))
            .ok_or_else(overflow)?;
        sum.checked_add(bytes).ok_or_else(overflow)
    })
}
