//! 把已构造的世界索引打包到当前渲染原点。叶顺序直接生成形体，避免另建身份映射。
use crate::{
    canvas_scene::CanvasWeatherShelter, canvas_wgpu::CanvasRenderError,
    canvas_world::CanvasWorldFrame,
};
pub(super) fn bytes(source: &CanvasWeatherShelter) -> u64 {
    16 + 32 * source.weather_nodes().len() as u64 + 64 * source.surface_volume_count() as u64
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
    debug_assert_eq!(words.len() as u64 * 4, bytes(source));
    Ok(words)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas_scene::{CanvasShelterShape, CanvasShelterVolume};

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
