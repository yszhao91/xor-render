//! 散射包的纯 CPU 容量/地址预检，失败之前不消费暂存或发出 GPU 命令。

pub(super) struct PacketLimits {
    pub used: u64,
    pub alignment: u64,
    pub capacity: u64,
    pub storage: u64,
    pub target_size: u64,
    pub dispatch: u32,
}

pub(super) struct PacketPlan {
    pub width: u32,
    pub bytes: u64,
    pub offset: u64,
    pub groups: (u32, u32),
    pub written_bytes: u64,
}

pub(super) fn plan<T>(
    writes: &[(usize, T)],
    base: u64,
    limits: PacketLimits,
) -> Option<PacketPlan> {
    let width_bytes = std::mem::size_of::<T>() as u64;
    if writes.len() < 256
        || width_bytes == 0
        || !width_bytes.is_multiple_of(4)
        || !base.is_multiple_of(4)
        || limits.alignment == 0
        || !limits.alignment.is_multiple_of(4)
        || limits.dispatch == 0
        || limits.target_size > limits.storage
        || !writes.windows(2).all(|pair| pair[0].0 < pair[1].0)
    {
        return None;
    }
    let width = u32::try_from(width_bytes / 4).ok()?;
    let count = u64::try_from(writes.len()).ok()?;
    let bytes = count
        .checked_mul(width_bytes.checked_add(4)?)?
        .checked_add(16)?;
    let offset =
        limits.used.checked_add(limits.alignment - 1)? / limits.alignment * limits.alignment;
    let written_bytes = count.checked_mul(width_bytes)?;
    let items = count.checked_mul(u64::from(width))?;
    let last = u64::try_from(writes.last()?.0).ok()?;
    let last_address = base.checked_add(last.checked_mul(width_bytes)?)?;
    let last_end = last_address.checked_add(width_bytes)?;
    if offset.checked_add(bytes)? > limits.capacity
        || bytes > limits.storage
        || last_end > limits.target_size
        || (last_end - 4) / 4 > u64::from(u32::MAX)
        || items > u64::from(u32::MAX)
        || items.div_ceil(64) > u64::from(limits.dispatch).pow(2)
    {
        return None;
    }
    let x = items.div_ceil(64).min(u64::from(limits.dispatch)) as u32;
    Some(PacketPlan {
        width,
        bytes,
        offset,
        groups: (x, items.div_ceil(u64::from(x) * 64) as u32),
        written_bytes,
    })
}

#[cfg(test)]
#[path = "packet_tests.rs"]
mod tests;
