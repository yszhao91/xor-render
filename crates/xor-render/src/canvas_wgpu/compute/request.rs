//! 请求只投影为有界资源形状；分配、创建和编码都在全部检查之后。
mod bindings;
mod buffers;
use super::{
    layout::BindingLayout, owner::ReadRange, types::*, ComputeBufferKind, ComputeDispatchRequest,
    ComputeError as Error,
};
pub(super) use bindings::shape_for as binding_shapes;
pub(super) use buffers::shape as buffer_shapes;

pub(super) struct BufferShape {
    pub slot: u32,
    pub kind: ComputeBufferKind,
    pub logical: u64,
    pub physical: u64,
    pub input: usize,
}
#[derive(Clone, Copy)]
pub(super) enum BoundResource {
    Buffer {
        index: usize,
        offset: u64,
        size: u64,
    },
    Texture {
        index: usize,
        view: ComputeTextureView,
        view_index: usize,
    },
    Sampler {
        index: usize,
    },
}
pub(super) struct BindingShape {
    pub group: u32,
    pub binding: u32,
    pub resource: BoundResource,
}
impl BindingShape {
    pub fn buffer_index(&self) -> Option<usize> {
        match self.resource {
            BoundResource::Buffer { index, .. } => Some(index),
            _ => None,
        }
    }
}
pub(super) struct RequestShape {
    pub buffers: Vec<BufferShape>,
    pub bindings: Vec<BindingShape>,
    pub reads: Vec<ReadRange>,
    pub buffer_bytes: u64,
    pub readback_gpu_bytes: u64,
    pub readback_cpu_bytes: usize,
    pub no_work: bool,
    pub images: super::images::ImageShapes,
    pub image_reads: Vec<super::images::ImageRead>,
}
pub(super) fn shape(
    program_bindings: &[BindingLayout],
    workgroup: [u32; 3],
    r: &ComputeDispatchRequest,
    limits: &wgpu::Limits,
    images: super::images::ImageShapes,
) -> Result<RequestShape, Error> {
    if r.workgroups
        .into_iter()
        .any(|n| n > limits.max_compute_workgroups_per_dimension)
    {
        return Err(Error::Invalid("dispatch维数超过设备限额".into()));
    }
    let count = r
        .workgroups
        .into_iter()
        .chain(workgroup)
        .try_fold(1u64, |n, v| n.checked_mul(u64::from(v)));
    if count.is_none_or(|n| n > (1 << 30)) {
        return Err(Error::Invalid("dispatch调用数超过首包有界工作量".into()));
    }
    let no_work = r.workgroups.contains(&0);
    let (buffers, buffer_bytes) = buffers::shape(r, limits, no_work)?;
    let bindings = bindings::shape(program_bindings, r, limits, &buffers, &images, no_work)?;
    if buffer_bytes
        .checked_add(images.bytes)
        .is_none_or(|v| v > MAX_BUFFER_BYTES)
    {
        return Err(Error::Invalid(
            "Buffer+Texture物理总量超过16MiB Host政策".into(),
        ));
    }
    if r.readback.len() + r.texture_readback.len() > MAX_READBACKS {
        return Err(Error::Invalid("读回范围超过16项".into()));
    }
    let mut reads = Vec::new();
    reads
        .try_reserve_exact(r.readback.len())
        .map_err(|_| Error::Invalid("读回目录分配失败".into()))?;
    let mut total = 0u64;
    for read in &r.readback {
        let index = buffers
            .binary_search_by_key(&read.buffer_slot, |b| b.slot)
            .map_err(|_| Error::Invalid("读回引用未知buffer slot".into()))?;
        let end = read
            .offset
            .checked_add(read.size)
            .ok_or_else(|| Error::Invalid("读回范围溢出".into()))?;
        if end > buffers[index].logical
            || !read.offset.is_multiple_of(4)
            || !read.size.is_multiple_of(4)
            || (!no_work && read.size == 0)
        {
            return Err(Error::Invalid("读回范围越界、空范围或Copy对齐不符".into()));
        }
        let next = total
            .checked_add(read.size)
            .ok_or_else(|| Error::Invalid("读回总量溢出".into()))?;
        if next > MAX_READBACK_BYTES {
            return Err(Error::Invalid("读回超过1MiB".into()));
        }
        reads.push(ReadRange {
            buffer_index: index,
            offset: read.offset,
            size: read.size,
            staging_offset: total,
            cpu_offset: total as usize,
        });
        total = next;
    }
    for index in 0..buffers.len() {
        if !bindings.iter().any(|b| b.buffer_index() == Some(index))
            && !reads.iter().any(|r| r.buffer_index == index)
        {
            return Err(Error::Invalid("请求含没有绑定或读回用途的buffer".into()));
        }
    }
    let (image_reads, gpu_total, cpu_total) = super::images::reads(&images, r, total, limits)?;
    for (index, t) in images.textures.iter().enumerate() {
        if !bindings
            .iter()
            .any(|b| matches!(b.resource,BoundResource::Texture{index:i,..}if i==index))
            && !image_reads.iter().any(|r| r.texture == index)
        {
            return Err(Error::Invalid(format!(
                "Texture slot{}无绑定或读回用途",
                t.slot
            )));
        }
    }
    for (index, _) in images.samplers.iter().enumerate() {
        if !bindings
            .iter()
            .any(|b| matches!(b.resource,BoundResource::Sampler{index:i}if i==index))
        {
            return Err(Error::Invalid("Sampler无绑定用途".into()));
        }
    }
    if gpu_total > limits.max_buffer_size {
        return Err(Error::Invalid("读回Buffer超过设备限额".into()));
    }
    Ok(RequestShape {
        buffers,
        bindings,
        reads,
        buffer_bytes,
        readback_gpu_bytes: gpu_total,
        readback_cpu_bytes: cpu_total as usize,
        no_work,
        images,
        image_reads,
    })
}

#[cfg(test)]
mod tests;
