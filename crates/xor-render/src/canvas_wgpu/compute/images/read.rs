use super::{
    super::{types::*, ComputeError as E},
    ImageShapes,
};
pub(in crate::canvas_wgpu::compute) struct ImageRead {
    pub texture: usize,
    pub mip: u32,
    pub origin: [u32; 3],
    pub extent: [u32; 3],
    pub row: u32,
    pub pitch: u32,
    pub staging_offset: u64,
    pub cpu_offset: usize,
    pub size: u64,
}
pub(in crate::canvas_wgpu::compute) fn reads(
    shapes: &ImageShapes,
    r: &ComputeDispatchRequest,
    buffer_total: u64,
    limits: &wgpu::Limits,
) -> Result<(Vec<ImageRead>, u64, u64), E> {
    from_ranges(shapes, &r.texture_readback, buffer_total, limits)
}
pub(in crate::canvas_wgpu::compute) fn from_ranges(
    shapes: &ImageShapes,
    ranges: &[ComputeTextureReadRange],
    buffer_total: u64,
    limits: &wgpu::Limits,
) -> Result<(Vec<ImageRead>, u64, u64), E> {
    let mut gpu = buffer_total;
    let mut cpu = buffer_total;
    let mut out = Vec::new();
    for read in ranges {
        let (index, t) = shapes.texture(read.texture_slot)?;
        let mip = t
            .mips
            .get(read.mip as usize)
            .ok_or_else(|| E::Invalid("Texture读回mip越界".into()))?;
        if read.extent.contains(&0)
            || read
                .origin
                .iter()
                .zip(read.extent)
                .zip(mip.extent)
                .any(|((a, n), max)| a.checked_add(n).is_none_or(|end| end > max))
        {
            return Err(E::Invalid("Texture读回origin/extent越界".into()));
        }
        let row = read.extent[0]
            .checked_mul(t.format.texel_bytes())
            .ok_or_else(|| E::Invalid("读回行宽溢出".into()))?;
        let pitch = row
            .checked_add(255)
            .map(|n| n / 256 * 256)
            .ok_or_else(|| E::Invalid("读回pitch溢出".into()))?;
        let rows = u64::from(read.extent[1]) * u64::from(read.extent[2]);
        let size = u64::from(row)
            .checked_mul(rows)
            .ok_or_else(|| E::Invalid("读回字节溢出".into()))?;
        gpu = gpu
            .checked_add(255)
            .map(|n| n / 256 * 256)
            .ok_or_else(|| E::Invalid("读回offset溢出".into()))?;
        out.push(ImageRead {
            texture: index,
            mip: read.mip,
            origin: read.origin,
            extent: read.extent,
            row,
            pitch,
            staging_offset: gpu,
            cpu_offset: cpu as usize,
            size,
        });
        gpu = gpu
            .checked_add(
                u64::from(pitch)
                    .checked_mul(rows)
                    .ok_or_else(|| E::Invalid("读回padded字节溢出".into()))?,
            )
            .ok_or_else(|| E::Invalid("读回总量溢出".into()))?;
        cpu = cpu
            .checked_add(size)
            .ok_or_else(|| E::Invalid("读回CPU总量溢出".into()))?;
        if cpu > MAX_READBACK_BYTES || gpu > limits.max_buffer_size {
            return Err(E::Invalid("Texture读回超过有界结果/设备Buffer容量".into()));
        }
    }
    Ok((out, gpu, cpu))
}
