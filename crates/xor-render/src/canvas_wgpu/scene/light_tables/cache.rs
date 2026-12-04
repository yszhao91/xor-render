//! 灯表只在来源数值变化时上传，扩容完整初始化新目标以保留取消恢复合同。
use super::LocalLight;
use crate::canvas_wgpu::{
    CanvasRenderError, resource_budget::ResourceLease, uploads::FrameUploads,
};
use std::ops::Range;

pub(in crate::canvas_wgpu::scene) struct LightTable {
    pub buffer: wgpu::Buffer,
    pub rows: Vec<LocalLight>,
    pub capacity: u64,
    pub lease: ResourceLease,
}
pub(in crate::canvas_wgpu::scene) struct LightTablePlan {
    pub rows: Vec<LocalLight>,
    pub ranges: Vec<Range<usize>>,
    pub capacity: u64,
    pub staging_bytes: u64,
}
impl LightTable {
    pub fn new(device: &wgpu::Device, lease: ResourceLease) -> Self {
        assert_eq!(lease.bytes(), 64, "初始灯表必须持有完整容量凭证");
        Self {
            buffer: buffer(device, 64),
            rows: Vec::new(),
            capacity: 64,
            lease,
        }
    }
    pub fn plan(
        &self,
        device: &wgpu::Device,
        rows: Vec<LocalLight>,
    ) -> Result<LightTablePlan, CanvasRenderError> {
        plan_rows(&device.limits(), self.capacity, &self.rows, rows)
    }

    /// 恢复只依据64B空种子规划；同来源旧镜像与较大旧容量均不能省略新表写入。
    pub(in crate::canvas_wgpu::scene) fn plan_initial(
        limits: &wgpu::Limits,
        rows: Vec<LocalLight>,
    ) -> Result<LightTablePlan, CanvasRenderError> {
        plan_rows(limits, 64, &[], rows)
    }
    pub fn commit(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        plan: LightTablePlan,
        new_lease: Option<ResourceLease>,
    ) -> u64 {
        if plan.capacity != self.capacity {
            let lease = new_lease.expect("扩容灯表已通过整体预算准入");
            assert_eq!(lease.bytes(), plan.capacity);
            self.buffer = buffer(device, plan.capacity);
            self.capacity = plan.capacity;
            self.lease = lease;
        }
        // 只有真实Copy目标进入重放日志；稳态0B的纯读票据由实际帧另行保留。
        if !plan.ranges.is_empty() {
            uploads.retain_resource(self.lease.clone());
        }
        let mut bytes = 0;
        for range in &plan.ranges {
            let data = bytemuck::cast_slice(&plan.rows[range.clone()]);
            uploads.write(encoder, &self.buffer, range.start as u64 * 64, data);
            bytes += data.len() as u64;
        }
        self.rows = plan.rows;
        bytes
    }
}

fn plan_rows(
    limits: &wgpu::Limits,
    old_capacity: u64,
    old_rows: &[LocalLight],
    rows: Vec<LocalLight>,
) -> Result<LightTablePlan, CanvasRenderError> {
    let required = (rows.len() as u64 * 64).max(64);
    let limit = limits
        .max_buffer_size
        .min(limits.max_storage_buffer_binding_size);
    // wgpu29 Storage whole binding有效长度必须为4B倍数；额度尾部不代表可绑定容量。
    let aligned_limit = limit - limit % 4;
    if !old_capacity.is_multiple_of(4) {
        return Err(CanvasRenderError::InvalidSceneLight {
            reason: "局部灯表实际容量未按4B对齐",
        });
    }
    if required > aligned_limit || old_capacity > aligned_limit {
        return Err(CanvasRenderError::SceneBufferCapacityExceeded {
            resource: "局部灯表",
            required_bytes: required.max(old_capacity),
            max_bytes: limit,
        });
    }
    let capacity = if required > old_capacity {
        required
            .checked_next_power_of_two()
            .unwrap_or(required)
            .min(aligned_limit)
            .max(required)
    } else {
        old_capacity
    };
    let mut ranges: Vec<Range<usize>> = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        if capacity != old_capacity || old_rows.get(index) != Some(row) {
            if let Some(last) = ranges.last_mut().filter(|r| r.end == index) {
                last.end += 1;
            } else {
                ranges.push(index..index + 1);
            }
        }
    }
    let staging_bytes = ranges.iter().map(|r| r.len() as u64 * 64 + 8).sum();
    Ok(LightTablePlan {
        rows,
        ranges,
        capacity,
        staging_bytes,
    })
}

#[cfg(test)]
mod tests;
fn buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Xor persistent local light rows"),
        size,
        usage: wgpu::BufferUsages::STORAGE
            | wgpu::BufferUsages::COPY_DST
            | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    })
}
