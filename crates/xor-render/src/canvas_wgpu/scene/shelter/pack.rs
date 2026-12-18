//! 把已构造的世界索引打包到当前渲染原点。叶顺序直接生成形体，避免另建身份映射。
use crate::{
    canvas_scene::CanvasWeatherShelter, canvas_wgpu::CanvasRenderError,
    canvas_world::CanvasWorldFrame,
};
// 每格保留 16 B。旧版天空以单精度存储；新表天空使用两对半精度，
// 每个方向独立量化 7 位，两个字的高位共同存天顶，无跨行读取。
fn pack_octant(sky: Option<[f32; 4]>, sun: Option<[f32; 9]>) -> [u32; 4] {
    let [r, g, b, v] = sky
        .unwrap_or([0., 0., 0., -1.])
        .map(|x| u32::from(half::f16::from_f32(x).to_bits()));
    let q = sun
        .unwrap_or_default()
        .map(|x| (x.sqrt() * 127.).round() as u32);
    let group = |i: usize| q[i] | (q[i + 1] << 7) | (q[i + 2] << 14) | (q[i + 3] << 21);
    [
        r | (g << 16),
        b | (v << 16),
        group(0) | ((q[8] & 15) << 28),
        group(4) | ((q[8] >> 4) << 28),
    ]
}
pub(super) fn bytes(source: &CanvasWeatherShelter) -> u64 {
    16 + 32 * source.weather_nodes().len() as u64
        + 64 * source.surface_volume_count() as u64
        + source.diffuse_transfer().map_or(0, |grid| {
            48 + 16 * grid.samples().len() as u64
                + grid.sun_transfer().map_or(0, |sun| 4 * sun.len() as u64)
        })
}
pub(super) fn encode(
    source: &CanvasWeatherShelter,
    frame: CanvasWorldFrame,
) -> Result<Vec<u32>, CanvasRenderError> {
    let local = |p| {
        frame
            .local_position(p)
            .map_err(|e| CanvasRenderError::InvalidWorldCoordinates {
                reason: e.to_string(),
            })
    };
    let nodes = source.weather_nodes();
    let first = 4 + 8 * nodes.len();
    let mut words = Vec::with_capacity((bytes(source) / 4) as usize);
    words.resize(first, 0);
    words[0] = nodes.len() as u32;
    words[1] = first as u32;
    // 表头有效通道位使纯光学区域不触发雨滴遍历，纯遮雨区域不增加干天查询。
    words[2] = u32::from(source.blocking_volume_count() > 0)
        | (u32::from(source.has_sky_occlusion()) << 1);
    for (i, n) in nodes.iter().enumerate() {
        let offset = 4 + 8 * i;
        let min = local(n.bounds.0)?.map(f32::to_bits);
        let max = local(n.bounds.1)?.map(f32::to_bits);
        words[offset..offset + 3].copy_from_slice(&min);
        words[offset + 3] = n.escape as u32;
        words[offset + 4..offset + 7].copy_from_slice(&max);
        if let Some(idx) = n.source {
            words[offset + 7] = 1 + ((words.len() - first) / 16) as u32;
            let v = &source.volumes()[idx];
            let (kind, extent) = v.shape.parameters();
            let [x, y, z, w] = v.rotation_xyzw;
            let norm = (x * x + y * y + z * z + w * w).sqrt().recip();
            words.extend(local(v.center_m)?.map(f32::to_bits));
            words.push(kind | (u32::from(v.blocks_weather) << 2));
            words.extend([-x, -y, -z, w].map(|c| (c * norm).to_bits()));
            words.extend(v.scale.map(|x| x.recip().to_bits()));
            words.push(v.blend_radius_m.to_bits());
            words.extend(extent.map(f32::to_bits));
            words.push(v.sky_visibility.to_bits());
        }
    }
    if let Some(grid) = source.diffuse_transfer() {
        // 第四个旧保留字为末尾传递表的字偏移。无表保持原始头和原有字节数。
        let dims = grid.resolution();
        let step = grid.spacing_m();
        let start = grid.origin_m();
        let lo = local(start)?;
        let hi = local(std::array::from_fn(|i| {
            start[i] + f64::from(step[i]) * f64::from(dims[i])
        }))?;
        if (0..3).any(|i| lo[i].abs().max(hi[i].abs()) * f32::EPSILON >= step[i] * 0.5) {
            return Err(CanvasRenderError::InvalidEnvironment {
                reason: "天空漫反射探针间距小于当前渲染原点可分辨距离",
            });
        }
        words[3] = words.len() as u32;
        words.extend(lo.map(f32::to_bits));
        words.push(0);
        words.extend(step.map(|x| x.recip().to_bits()));
        words.push(0);
        words.extend(dims);
        if let Some(sun) = grid.sun_octants() {
            words.push(u32::MAX);
            for (&sky, &directional) in grid.samples().iter().zip(sun) {
                words.extend(pack_octant(sky, directional));
            }
        } else {
            words.push(0);
            for sample in grid.samples() {
                // 天空通道为负的样点不进插值分母，零亮度的有效点则必须计入。
                words.extend(sample.unwrap_or([0., 0., 0., -1.]).map(f32::to_bits));
            }
        }
        if let Some(sun) = grid.sun_transfer() {
            // 表头第 12 字为五向系数的绝对字偏移。暗部精度优先，每点只多读一个字。
            let offset = words[3] as usize + 11;
            words[offset] = words.len() as u32;
            for sample in sun {
                let packed = sample.unwrap_or_default().iter().enumerate().fold(
                    0u32,
                    |bits, (axis, value)| {
                        bits | (((value.sqrt() * 63.).round() as u32) << (axis * 6))
                    },
                );
                words.push(packed);
            }
        }
    }
    debug_assert_eq!(words.len() as u64 * 4, bytes(source));
    Ok(words)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas_scene::{CanvasShelterShape, CanvasShelterVolume};

    #[test]
    fn diffuse_transfer_octants_fit_original_sky_stride_and_keep_holes() {
        let mut sky = vec![None; 8];
        sky[0] = Some([0.5, 0., 0., 1.]);
        let mut sun = vec![None; 8];
        sun[0] = Some([1., 0., 0., 0., 0., 0., 0., 1., 1.]);
        let grid = crate::canvas_scene::CanvasDiffuseTransfer::new([0.; 3], [1.; 3], [2; 3], sky)
            .unwrap()
            .with_sun_octants(sun)
            .unwrap();
        let s = CanvasWeatherShelter::new(vec![], vec![])
            .unwrap()
            .with_diffuse_transfer(Some(grid.into()));
        let table = encode(&s, CanvasWorldFrame::default()).unwrap();
        assert_eq!(bytes(&s), 16 + 48 + 16 * 8);
        assert_eq!(table[15], u32::MAX);
        assert_eq!(
            &table[16..20],
            &[0x3800, 0x3c00_0000, 0xf000_007f, 0x7fe0_0000]
        );
        assert_eq!(&table[20..24], &[0, 0xbc00_0000, 0, 0]);
    }

    #[test]
    fn diffuse_transfer_solar_packing_adds_one_word_per_probe() {
        let grid = crate::canvas_scene::CanvasDiffuseTransfer::new(
            [0.; 3],
            [1.; 3],
            [2; 3],
            vec![Some([0.1; 4]); 8],
        )
        .unwrap()
        .with_sun_transfer(vec![Some([0., 0.25, 1., 0., 1.]); 8])
        .unwrap();
        let s = CanvasWeatherShelter::new(vec![], vec![])
            .unwrap()
            .with_diffuse_transfer(Some(grid.into()));
        let table = encode(&s, CanvasWorldFrame::default()).unwrap();
        assert_eq!(bytes(&s), 16 + 48 + 20 * 8);
        assert_eq!(table[15], 48);
        assert_eq!(&table[48..], &[(32 << 6) | (63 << 12) | (63 << 24); 8]);
    }

    #[test]
    fn diffuse_transfer_has_independent_origin_null_and_capacity_in_one_shelter_table() {
        let start = [1e9 + 1., -2., 3.];
        let mut rows = vec![None; 8];
        rows[7] = Some([0.25, 0.5, 0.75, 0.]);
        let grid =
            crate::canvas_scene::CanvasDiffuseTransfer::new(start, [1., 0.5, 2.], [2; 3], rows)
                .unwrap();
        let scene = CanvasWeatherShelter::new(vec![], vec![])
            .unwrap()
            .with_diffuse_transfer(Some(grid.into()));
        let frame = CanvasWorldFrame::new([1e9, 0., 0.], 0.001).unwrap();
        let t = encode(&scene, frame).unwrap();
        assert_eq!(bytes(&scene), 16 + 48 + 8 * 16);
        assert_eq!(&t[..4], &[0, 4, 0, 4]);
        assert_eq!(&t[4..7], &[1_f32, -2., 3.].map(f32::to_bits));
        assert_eq!(&t[8..11], &[1_f32, 2., 0.5].map(f32::to_bits));
        assert_eq!(&t[12..16], &[2, 2, 2, 0]);
        assert_eq!(f32::from_bits(t[19]), -1.);
        assert_eq!(&t[44..], &[0.25_f32, 0.5, 0.75, 0.].map(f32::to_bits));
        assert!(encode(&scene, CanvasWorldFrame::default()).is_err());
    }

    #[test]
    fn single_shelter_preserves_112_byte_layout_and_channel_bits() {
        for (blocks_weather, sky_visibility, channels) in
            [(true, 1., 1), (false, 0.25, 2), (true, 0., 3)]
        {
            let volume = CanvasShelterVolume {
                center_m: [0.; 3],
                scale: [1.; 3],
                rotation_xyzw: [0., 0., 0., 1.],
                shape: CanvasShelterShape::Sphere { radius_m: 2. },
                blend_radius_m: 0.25,
                exposure: 0.6,
                affects_listener: true,
                blocks_weather,
                sky_visibility,
            };
            let s = CanvasWeatherShelter::new(vec![volume], vec![]).unwrap();
            let table = encode(&s, CanvasWorldFrame::default()).unwrap();
            assert_eq!(bytes(&s), 112);
            assert_eq!(&table[..4], &[1, 12, channels, 0]);
            assert_eq!(table[15], if blocks_weather { 5 } else { 1 });
            assert_eq!(f32::from_bits(table[27]), sky_visibility);
        }
    }
}
