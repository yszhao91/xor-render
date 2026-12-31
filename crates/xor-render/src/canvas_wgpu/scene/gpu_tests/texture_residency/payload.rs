//! 实际tail descriptor、每层字节和原收费凭证；不从CPU缓存替代GPU回读。
use super::fixture as f;
use super::*;

pub(in crate::canvas_wgpu::scene::gpu_tests) fn verify(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    assets: &RenderAssetSnapshot,
    firsts: [u32; 5],
    label: &str,
) {
    let cache = renderer.scene.materials.as_ref().unwrap();
    let mut physical = std::collections::HashSet::new();
    let mut total = 0;
    let mut facts = Vec::new();
    let mut expected_scales = Vec::new();
    for (slot, (asset, first)) in assets.textures.iter().zip(firsts).enumerate() {
        let (texture, lease) = cache.test_asset_texture_with_resource(&asset.key);
        let resident = &asset.mips[first as usize];
        assert_eq!(
            [texture.width(), texture.height()],
            [resident.width, resident.height]
        );
        assert_eq!(
            texture.mip_level_count() as usize,
            asset.mips.len() - first as usize
        );
        assert_eq!(
            texture.format(),
            if asset.srgb {
                wgpu::TextureFormat::Rgba8UnormSrgb
            } else {
                wgpu::TextureFormat::Rgba8Unorm
            }
        );
        let mut bytes = 0;
        for (physical, source) in asset.mips[first as usize..].iter().enumerate() {
            let raw = read_mip(
                &texture,
                physical as u32,
                [source.width, source.height],
                context,
            );
            assert_eq!(
                raw.as_slice(),
                source.rgba8.as_ref(),
                "slot{slot} source{} -> physical{physical}",
                physical + first as usize
            );
            bytes += raw.len() as u64;
            super::super::image::save(&format!("{label}-slot{slot}-mip{physical}"), "rgba", &raw);
        }
        assert_eq!(lease.bytes(), bytes);
        // 无 BC 设备也会用此路径读取共享同一作者链的多个逻辑槽。
        if physical.insert(lease.allocation_identity()) {
            total += bytes;
        }
        let power = 2.0_f64.powi(first as i32);
        expected_scales.extend([
            (f64::from(asset.mips[0].width) / (power * f64::from(resident.width))) as f32,
            (f64::from(asset.mips[0].height) / (power * f64::from(resident.height))) as f32,
        ]);
        facts.push(serde_json::json!({"slot":slot,"source_extent":[asset.mips[0].width,asset.mips[0].height],
            "first":first,"actual_extent":[texture.width(),texture.height()],"actual_mips":texture.mip_level_count(),
            "actual_bytes":bytes,"actual_fee":lease.bytes(),"actual_id":lease.id(),"format":format!("{:?}",texture.format())}));
    }
    let mut expected = expected_scales
        .into_iter()
        .map(f32::to_bits)
        .collect::<Vec<_>>();
    expected.extend([0, super::sampling_probe::FIVE_SLOT_READS]);
    let actual = super::sampling_probe::words(renderer, context, &format!("{label}-sampling48"));
    assert_eq!(actual, expected);
    assert_eq!(cache.resident_stats().current_asset_capacity_bytes, total);
    // 五槽夹具只在自发光引用上有差异，来源尺寸不同须分别计费。
    let variants = renderer
        .scene
        .mesh
        .batches
        .iter()
        .map(|batch| batch.material.textures.emissive.as_deref())
        .collect::<std::collections::HashSet<_>>();
    assert_eq!(cache.test_sampling_owners().len(), variants.len());
    assert_eq!(cache.sampling_capacity_bytes(), 288 * variants.len() as u64);
    f::json(
        &format!("{label}-payload"),
        serde_json::json!({"actual_pages":facts,"actual_total_bytes":total,
        "sampling_expected_words":expected,"sampling_actual_words":actual,"diagnostics":renderer.diagnostics()}),
    );
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn read_mip(
    texture: &wgpu::Texture,
    mip: u32,
    extent: [u32; 2],
    context: &Arc<GpuContext>,
) -> Vec<u8> {
    let device = context.device();
    let [width, height] = extent;
    let stride = (width * 4).div_ceil(256) * 256;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("E52 actualtail readback"),
        size: u64::from(stride) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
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
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    let (tx, rx) = std::sync::mpsc::channel();
    encoder.map_buffer_on_submit(&buffer, wgpu::MapMode::Read, .., move |result| {
        tx.send(result).unwrap()
    });
    context.queue().submit([encoder.finish()]);
    super::super::target_budget::support::wait(device);
    rx.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
    let result = buffer
        .slice(..)
        .get_mapped_range()
        .chunks_exact(stride as usize)
        .flat_map(|row| row[..width as usize * 4].iter().copied())
        .collect();
    buffer.unmap();
    result
}
