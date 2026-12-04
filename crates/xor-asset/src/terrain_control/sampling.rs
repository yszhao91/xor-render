//! 四邻点bilinear沿uv*(dimensions-1)；局部/世界空间转换仍归原Terrain表面所有者。
use super::{limits::invalid, TerrainControlPayload};
use xor_base::XorResult;
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TerrainControlSample {
    pub premultiplied_weights: [f32; 3],
    pub coverage: f32,
}
/// UV有限后夹到闭域，整数边界直接读同一texel；不使用纹理半texel坐标。
pub fn sample_control(
    source: &TerrainControlPayload,
    uv: [f32; 2],
) -> XorResult<TerrainControlSample> {
    if uv.iter().any(|value| !value.is_finite()) {
        return Err(invalid("采样UV必须有限"));
    }
    let x = uv[0].clamp(0., 1.) * (source.width() - 1) as f32;
    let z = uv[1].clamp(0., 1.) * (source.height() - 1) as f32;
    let x0 = x.floor() as u32;
    let z0 = z.floor() as u32;
    let x1 = (x0 + 1).min(source.width() - 1);
    let z1 = (z0 + 1).min(source.height() - 1);
    let fetch = |ix, iz, channel| {
        f32::from(
            source.rgba()[((u64::from(iz) * u64::from(source.width()) + u64::from(ix)) * 4)
                as usize
                + channel],
        ) / 255.
    };
    let mix = |a: f32, b: f32, t: f32| a * (1. - t) + b * t;
    let values: [f32; 4] = std::array::from_fn(|c| {
        mix(
            mix(fetch(x0, z0, c), fetch(x1, z0, c), x - x0 as f32),
            mix(fetch(x0, z1, c), fetch(x1, z1, c), x - x0 as f32),
            z - z0 as f32,
        )
    });
    Ok(TerrainControlSample {
        premultiplied_weights: [values[0], values[1], values[2]],
        coverage: values[3],
    })
}
