//! 读回物理/CPU/目录联合准入唯一核；结果继续只保原Target CPU票据。
use super::*;
use crate::canvas_wgpu::resource_budget::{ResourceBudget, ResourceLease};
pub(in crate::canvas_wgpu::compute) struct ReadbackPlan {
    pub data: Vec<u8>,
    pub outputs: Vec<ComputeReadbackBuffer>,
    pub texture_outputs: Vec<ComputeReadbackTexture>,
    pub staging_lease: Option<ResourceLease>,
    pub cpu_lease: Option<ResourceLease>,
    pub extra_cpu_lease: Option<ResourceLease>,
}
pub(in crate::canvas_wgpu::compute) fn reserve(
    target_budget: &ResourceBudget,
    shape: &request::RequestShape,
) -> Result<ReadbackPlan, Error> {
    let expected_metadata = shape
        .reads
        .len()
        .checked_mul(std::mem::size_of::<ComputeReadbackBuffer>())
        .ok_or_else(|| Error::Invalid("结果目录容量溢出".into()))?;
    let expected_metadata = expected_metadata
        .checked_add(
            shape
                .image_reads
                .len()
                .checked_mul(std::mem::size_of::<ComputeReadbackTexture>())
                .ok_or_else(|| Error::Invalid("纹理结果目录容量溢出".into()))?,
        )
        .ok_or_else(|| Error::Invalid("联合结果目录溢出".into()))?;
    let arc_bytes = if shape.reads.is_empty() && shape.image_reads.is_empty() {
        0
    } else {
        std::mem::size_of::<ReadbackData>() + 2 * std::mem::size_of::<usize>()
    };
    let expected_cpu = shape
        .readback_cpu_bytes
        .checked_add(expected_metadata)
        .and_then(|n| n.checked_add(arc_bytes))
        .ok_or_else(|| Error::Invalid("结果CPU容量溢出".into()))?;
    let target_total = shape
        .readback_gpu_bytes
        .checked_add(expected_cpu as u64)
        .ok_or_else(|| Error::Invalid("读回联合容量溢出".into()))?;
    let mut target = target_budget.reserve(target_total)?;
    let mut data = Vec::new();
    data.try_reserve_exact(shape.readback_cpu_bytes)
        .map_err(|_| Error::Invalid("读回CPU分配失败".into()))?;
    data.resize(shape.readback_cpu_bytes, 0);
    let mut outputs = Vec::new();
    outputs
        .try_reserve_exact(shape.reads.len())
        .map_err(|_| Error::Invalid("读回输出目录分配失败".into()))?;
    for read in &shape.reads {
        outputs.push(ComputeReadbackBuffer {
            slot: shape.buffers[read.buffer_index].slot,
            offset: read.offset,
            range: read.cpu_offset..read.cpu_offset + read.size as usize,
            data: None,
        });
    }
    let mut texture_outputs = Vec::new();
    texture_outputs
        .try_reserve_exact(shape.image_reads.len())
        .map_err(|_| Error::Invalid("纹理结果目录分配失败".into()))?;
    for read in &shape.image_reads {
        let t = &shape.images.textures[read.texture];
        texture_outputs.push(ComputeReadbackTexture {
            slot: t.slot,
            mip: read.mip,
            origin: read.origin,
            extent: read.extent,
            format: t.format,
            range: read.cpu_offset..read.cpu_offset + read.size as usize,
            data: None,
        });
    }
    let metadata = outputs
        .capacity()
        .checked_mul(std::mem::size_of::<ComputeReadbackBuffer>())
        .ok_or_else(|| Error::Invalid("实际结果目录容量溢出".into()))?;
    let metadata = metadata
        .checked_add(
            texture_outputs
                .capacity()
                .checked_mul(std::mem::size_of::<ComputeReadbackTexture>())
                .ok_or_else(|| Error::Invalid("实际纹理目录溢出".into()))?,
        )
        .ok_or_else(|| Error::Invalid("实际联合结果目录溢出".into()))?;
    let cpu_bytes = data
        .capacity()
        .checked_add(metadata)
        .and_then(|n| n.checked_add(arc_bytes))
        .ok_or_else(|| Error::Invalid("实际结果CPU容量溢出".into()))?;
    let extra = cpu_bytes
        .checked_sub(expected_cpu)
        .ok_or_else(|| Error::Invalid("实际CPU capacity小于计划".into()))?;
    let extra_cpu_lease = if extra == 0 {
        None
    } else {
        Some(target_budget.reserve(extra as u64)?.lease(extra as u64)?)
    };
    let staging_lease = if shape.readback_gpu_bytes == 0 {
        None
    } else {
        Some(target.lease(shape.readback_gpu_bytes)?)
    };
    let cpu_lease = if cpu_bytes == 0 {
        None
    } else {
        Some(target.lease(expected_cpu as u64)?)
    };
    Ok(ReadbackPlan {
        data,
        outputs,
        texture_outputs,
        staging_lease,
        cpu_lease,
        extra_cpu_lease,
    })
}
