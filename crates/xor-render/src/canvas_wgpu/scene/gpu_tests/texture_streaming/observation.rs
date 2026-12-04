//! 真实所有mip原件及同收费凭证；不从CPU目录替代GPU内容证明。
use super::*;
pub(super) fn json(label: &str, value: serde_json::Value) {
    super::super::image::save(label, "json", &serde_json::to_vec_pretty(&value).unwrap());
}
pub(super) fn firsts(renderer: &WgpuCanvasRenderer) -> [u32; 2] {
    let directory = renderer
        .scene
        .materials
        .as_ref()
        .unwrap()
        .texture_graph_layout();
    ["revision-image", "stream-emissive"].map(|key| {
        directory
            .iter()
            .find(|t| t.key == key)
            .unwrap()
            .first_source_mip
    })
}
pub(super) fn payload(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    assets: &RenderAssetSnapshot,
    firsts: [u32; 2],
    label: &str,
) {
    let cache = renderer.scene.materials.as_ref().unwrap();
    let mut total = 0;
    let mut facts = Vec::new();
    for ((key, first), slot) in ["revision-image", "stream-emissive"]
        .into_iter()
        .zip(firsts)
        .zip(0..)
    {
        let asset = assets.texture(key).unwrap();
        let (texture, lease) = cache.test_asset_texture_with_resource(key);
        let tail = &asset.mips[first as usize..];
        assert_eq!(
            (texture.width(), texture.height(), texture.mip_level_count()),
            (tail[0].width, tail[0].height, tail.len() as u32)
        );
        let mut bytes = 0;
        for (level, source) in tail.iter().enumerate() {
            let raw = read_mip(context, &texture, level as u32, 4);
            super::super::image::save(&format!("{label}-slot{slot}-mip{level}"), "rgba", &raw);
            assert_eq!(raw.as_slice(), source.rgba8.as_ref());
            bytes += raw.len() as u64;
        }
        assert_eq!(lease.bytes(), bytes);
        total += bytes;
        facts.push(serde_json::json!({"key":key,"first":first,"revision":asset.revision,"actual_bytes":bytes,"allocation":lease.id()}));
    }
    let planes = cache
        .test_normal_moment_planes(Some("revision-image"))
        .unwrap();
    let moment = assets.normal_statistics("revision-image").unwrap();
    let first = firsts[0] as usize;
    for (plane, (texture, lease)) in planes.iter().enumerate() {
        let mut bytes = 0;
        for (level, source) in moment.chain.mips[first..].iter().enumerate() {
            let raw = read_mip(context, texture, level as u32, 8);
            super::super::image::save(&format!("{label}-plane{plane}-mip{level}"), "rgba16f", &raw);
            let expected = if plane == 0 {
                &source.mean_qxx
            } else {
                &source.qyy_cross
            };
            assert_eq!(raw.as_slice(), expected.as_ref());
            bytes += raw.len() as u64;
        }
        assert_eq!(lease.bytes(), bytes);
        total += bytes;
    }
    let descriptor = &cache.normal_statistics_graph_layout()[0];
    assert_eq!(
        (descriptor.first_source_mip, descriptor.texture_revision),
        (
            firsts[0],
            assets.texture("revision-image").unwrap().revision
        )
    );
    assert_eq!(
        cache.resident_stats().current_capacity_bytes,
        268 + 16 + total
    );
    json(
        &format!("{label}-payload"),
        serde_json::json!({"actual_sources":facts,"paired_planes":2,"actual_total":total,"current":cache.resident_stats().current_capacity_bytes,"streaming":renderer.scene.texture_streaming_stats()}),
    );
}
fn read_mip(context: &Arc<GpuContext>, texture: &wgpu::Texture, mip: u32, bpp: u32) -> Vec<u8> {
    let [w, h] = [
        (texture.width() >> mip).max(1),
        (texture.height() >> mip).max(1),
    ];
    let row = w * bpp;
    let stride = row.div_ceil(256) * 256;
    let buffer = context.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("E83 actual all-mip readback"),
        size: u64::from(stride) * u64::from(h),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = context.device().create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: mip,
            origin: Default::default(),
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(stride),
                rows_per_image: Some(h),
            },
        },
        wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
    let (tx, rx) = std::sync::mpsc::channel();
    encoder.map_buffer_on_submit(&buffer, wgpu::MapMode::Read, .., move |r| {
        tx.send(r).unwrap()
    });
    context.queue().submit([encoder.finish()]);
    super::super::target_budget::support::wait(context.device());
    rx.recv_timeout(std::time::Duration::from_secs(5))
        .unwrap()
        .unwrap();
    let raw = buffer
        .slice(..)
        .get_mapped_range()
        .chunks_exact(stride as usize)
        .flat_map(|r| r[..row as usize].iter().copied())
        .collect();
    buffer.unmap();
    raw
}
