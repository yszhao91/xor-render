//! 把已构造的世界索引打包到当前渲染原点。叶顺序直接生成形体，避免另建身份映射。
use crate::{
    canvas_scene::CanvasWeatherShelter, canvas_wgpu::CanvasRenderError,
    canvas_world::CanvasWorldFrame,
};
pub(super) fn bytes(source: &CanvasWeatherShelter) -> u64 {
    16 + 32 * source.weather_nodes().len() as u64 + 64 * source.blocking_volume_count() as u64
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
            words.push(kind);
            words.extend([-x, -y, -z, w].map(|c| (c * norm).to_bits()));
            words.extend(v.scale.map(|x| x.recip().to_bits()));
            words.push(v.blend_radius_m.to_bits());
            words.extend(extent.map(f32::to_bits));
            words.push(0);
        }
    }
    debug_assert_eq!(words.len() as u64 * 4, bytes(source));
    Ok(words)
}
