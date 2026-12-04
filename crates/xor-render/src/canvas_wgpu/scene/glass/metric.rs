//! 实际source A和instance B合成的逆度量；不把未保留的source声明猜作I。
use bytemuck::{Pod, Zeroable};
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub(in crate::canvas_wgpu::scene) struct GlassDraw {
    pub inverse: [[f32; 4]; 3],
    pub flags: [u32; 4],
}
impl GlassDraw {
    pub(in crate::canvas_wgpu::scene) fn prepare(
        source: Option<xor_asset::ModelVolumeTransform>,
        model: [[f32; 4]; 4],
        required: bool,
    ) -> Result<Self, &'static str> {
        if !required {
            return Ok(Self {
                inverse: [[0.; 4]; 3],
                flags: [0; 4],
            });
        }
        let a = source
            .ok_or("正厚度玻璃缺少真实source变换")?
            .baked_from_mesh;
        let product = std::array::from_fn(|column| {
            std::array::from_fn(|row| {
                (0..3)
                    .map(|i| f64::from(model[i][row]) * a[column][i])
                    .sum()
            })
        });
        let inverse = xor_asset::ModelVolumeTransform {
            baked_from_mesh: product,
        }
        .inverse_linear()
        .map_err(|_| "玻璃source×instance必须有限且可逆")?;
        let narrowed =
            inverse.map(|column| [column[0] as f32, column[1] as f32, column[2] as f32, 0.]);
        if narrowed.iter().flatten().any(|v| !v.is_finite())
            || narrowed.iter().any(|v| v[..3].iter().all(|x| *x == 0.))
        {
            return Err("玻璃逆度量不能保守表示为有限f32");
        }
        // f64可逆并不保证f32缩窄后仍有三维秩，不能上传退化度量使光程误回零。
        xor_asset::ModelVolumeTransform {
            baked_from_mesh: narrowed.map(|c| [f64::from(c[0]), f64::from(c[1]), f64::from(c[2])]),
        }
        .validate()
        .map_err(|_| "玻璃逆度量缩窄后必须保持可逆")?;
        Ok(Self {
            inverse: narrowed,
            flags: [1, 0, 0, 0],
        })
    }
}
#[cfg(test)]
mod tests;
