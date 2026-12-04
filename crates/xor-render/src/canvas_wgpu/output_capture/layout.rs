//! 全部尺寸和字节在业务编码之前核对；不把设备最大尺寸当可用预算。
use super::{CanvasCaptureError as Error, CanvasCaptureRequest};
#[derive(Clone, Copy, Debug)]
pub(super) struct Plane {
    pub bpp: u32,
    pub cpu_bpp: u32,
    pub padded_row: u32,
    pub gpu_offset: u64,
    pub cpu_offset: usize,
}
#[derive(Clone, Debug)]
pub(super) struct CaptureLayout {
    pub planes: [Option<Plane>; 5],
    pub gpu_bytes: u64,
    pub cpu_bytes: usize,
    pub work_bytes: usize,
    pub sdr_bytes: u64,
    pub total_bytes: u64,
}
impl CaptureLayout {
    pub fn new(limits: &wgpu::Limits, r: &CanvasCaptureRequest) -> Result<Self, Error> {
        let [w, h] = r.target_extent;
        if r.view_id.is_empty()
            || r.view_id.len() > 4096
            || w == 0
            || h == 0
            || r.rect.width > i32::MAX as u32 / 32
            || r.rect.height > i32::MAX as u32
            || w > limits.max_texture_dimension_2d
            || h > limits.max_texture_dimension_2d
            || r.rect.clipped(w, h) != Some(r.rect)
            || !r.channels.selected().contains(&true)
        {
            return Err(Error::Invalid(
                "非空视图/通道和完整非零区域必须满足实际设备尺寸",
            ));
        }
        let mut gpu = 0u64;
        let mut cpu = 0u64;
        let mut planes = [None; 5];
        for (i, ((enabled, bpp), cpu_bpp)) in r
            .channels
            .selected()
            .into_iter()
            .zip([4u64, 8, 4, 8, 4])
            .zip([4u64, 16, 4, 8, 4])
            .enumerate()
        {
            if !enabled {
                continue;
            }
            let row = u64::from(r.rect.width)
                .checked_mul(bpp)
                .ok_or(Error::ArithmeticOverflow)?;
            let padded = row.checked_add(255).ok_or(Error::ArithmeticOverflow)? / 256 * 256;
            planes[i] = Some(Plane {
                bpp: bpp as u32,
                cpu_bpp: cpu_bpp as u32,
                padded_row: u32::try_from(padded).map_err(|_| Error::ArithmeticOverflow)?,
                gpu_offset: gpu,
                cpu_offset: usize::try_from(cpu).map_err(|_| Error::ArithmeticOverflow)?,
            });
            gpu = gpu
                .checked_add(
                    padded
                        .checked_mul(u64::from(r.rect.height))
                        .ok_or(Error::ArithmeticOverflow)?,
                )
                .ok_or(Error::ArithmeticOverflow)?;
            cpu = cpu
                .checked_add(
                    u64::from(r.rect.width)
                        .checked_mul(cpu_bpp)
                        .and_then(|v| v.checked_mul(u64::from(r.rect.height)))
                        .ok_or(Error::ArithmeticOverflow)?,
                )
                .ok_or(Error::ArithmeticOverflow)?;
        }
        if gpu > limits.max_buffer_size {
            return Err(Error::Capacity {
                required_bytes: gpu,
                limit_bytes: limits.max_buffer_size,
            });
        }
        // PNG只借原行；EXR按所选FLOAT HDR/Depth、HALF Normal、UINT ID收费。
        let exr_bpp: u64 = r
            .channels
            .selected()
            .into_iter()
            .zip([0, 16, 4, 8, 4])
            .filter_map(|(enabled, bytes)| enabled.then_some(bytes))
            .sum();
        let work = if exr_bpp != 0 {
            u64::from(r.rect.width)
                .checked_mul(exr_bpp)
                .and_then(|v| v.checked_add(4096))
                .ok_or(Error::ArithmeticOverflow)?
        } else {
            0
        };
        let sdr_bytes = u64::from(w)
            .checked_mul(u64::from(h))
            .and_then(|v| v.checked_mul(4))
            .ok_or(Error::ArithmeticOverflow)?;
        let total = gpu
            .checked_add(cpu)
            .and_then(|v| v.checked_add(work))
            .and_then(|v| v.checked_add(sdr_bytes))
            .and_then(|v| v.checked_add(r.view_id.capacity() as u64))
            .ok_or(Error::ArithmeticOverflow)?;
        Ok(Self {
            planes,
            gpu_bytes: gpu,
            cpu_bytes: usize::try_from(cpu).map_err(|_| Error::ArithmeticOverflow)?,
            work_bytes: usize::try_from(work).map_err(|_| Error::ArithmeticOverflow)?,
            sdr_bytes,
            total_bytes: total,
        })
    }
}
pub(super) fn zeroed(bytes: usize) -> Result<Vec<u8>, Error> {
    let mut data = Vec::new();
    data.try_reserve_exact(bytes)
        .map_err(|_| Error::Allocation)?;
    data.resize(bytes, 0);
    Ok(data)
}
