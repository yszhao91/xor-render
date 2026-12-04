use super::*;
pub(in crate::canvas_wgpu::compute) fn shape<'a>(
    r: impl Into<ShaderResourceInputs<'a>>,
    limits: &wgpu::Limits,
    no_work: bool,
) -> Result<(Vec<BufferShape>, u64), Error> {
    let r: ShaderResourceInputs<'a> = r.into();
    if r.buffers.len() > MAX_BUFFERS {
        return Err(Error::Invalid("buffer目录超过64项".into()));
    }
    let mut result = Vec::new();
    result
        .try_reserve_exact(r.buffers.len())
        .map_err(|_| Error::Invalid("buffer目录分配失败".into()))?;
    let mut total = 0u64;
    for (input, b) in r.buffers.iter().enumerate() {
        if b.initial.len() as u64 > b.size || (!no_work && b.size == 0) {
            return Err(Error::Invalid("buffer初始化越界或执行buffer为空".into()));
        }
        let physical = b
            .size
            .max(4)
            .checked_add(3)
            .map(|n| n / 4 * 4)
            .ok_or_else(|| Error::Invalid("buffer对齐容量溢出".into()))?;
        total = total
            .checked_add(physical)
            .ok_or_else(|| Error::Invalid("buffer总量溢出".into()))?;
        if total > MAX_BUFFER_BYTES || physical > limits.max_buffer_size {
            return Err(Error::Invalid("buffer物理容量超过首包/设备限额".into()));
        }
        result.push(BufferShape {
            slot: b.slot,
            kind: b.kind,
            logical: b.size,
            physical,
            input,
        });
    }
    result.sort_unstable_by_key(|b| b.slot);
    if result.windows(2).any(|p| p[0].slot == p[1].slot) {
        return Err(Error::Invalid("重复buffer slot".into()));
    }
    Ok((result, total))
}
