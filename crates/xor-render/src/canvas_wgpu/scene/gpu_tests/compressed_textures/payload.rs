//! 实际BC7块COPY_SRC回读与actual lease；没有额外生产权限或CPU替代GPU。
use super::{fixture as f, *};
pub(super) fn verify(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    assets: &RenderAssetSnapshot,
    first: u32,
    label: &str,
) {
    let cache = renderer.scene.materials.as_ref().unwrap();
    // 固定数据只有 sRGB、线性两条源链，逐槽核验每个 mip，逐分配计费。
    let mut owners = std::collections::HashMap::new();
    let mut actual_total = 0;
    let mut facts = Vec::new();
    for (slot, asset) in assets.textures.iter().enumerate() {
        let chain = asset.cooked_bc7.as_ref().unwrap();
        let (texture, lease) = cache.test_asset_texture_with_resource(&asset.key);
        let base = &chain.mips[first as usize];
        assert_eq!(
            [texture.width(), texture.height()],
            [base.width, base.height]
        );
        assert_eq!(
            texture.mip_level_count() as usize,
            chain.mips.len() - first as usize
        );
        assert_eq!(
            texture.format(),
            if asset.srgb {
                wgpu::TextureFormat::Bc7RgbaUnormSrgb
            } else {
                wgpu::TextureFormat::Bc7RgbaUnorm
            }
        );
        let mut bytes = 0;
        for (level, mip) in chain.mips[first as usize..].iter().enumerate() {
            let raw = read(&texture, level as u32, [mip.width, mip.height], context);
            super::super::image::save(&format!("{label}-slot{slot}-mip{level}"), "bc7", &raw);
            assert_eq!(raw.as_slice(), mip.blocks.as_ref());
            bytes += raw.len() as u64;
        }
        assert_eq!(lease.bytes(), bytes);
        let id = lease.allocation_identity();
        if let Some(previous) = owners.insert(asset.srgb, id) {
            assert_eq!(previous, id, "同一颜色空间的相同块链应共享分配");
        } else {
            actual_total += bytes;
        }
        let descriptor = cache
            .texture_graph_layout()
            .iter()
            .find(|d| d.key == asset.key)
            .unwrap();
        assert!(descriptor.format.is_bc7());
        assert_eq!(descriptor.logical_bytes(), Some(bytes));
        assert_eq!(
            descriptor.derived_payload_digest,
            Some(chain.encoded_payload_digest)
        );
        facts.push(serde_json::json!({"slot":slot,"actual_descriptor":{
            "key":descriptor.key,"source_revision":descriptor.source_revision,
            "first_source_mip":descriptor.first_source_mip,"extent":descriptor.extent,
            "mip_count":descriptor.mip_count,"format":descriptor.format,
            "derived_payload_digest":descriptor.derived_payload_digest},"actual_fee":lease.bytes(),
            "actual_lease_id":lease.id(),"actual_format":format!("{:?}",texture.format())}));
    }
    assert_eq!(
        cache.resident_stats().current_asset_capacity_bytes,
        actual_total
    );
    assert_eq!(assets.textures.len(), 5);
    assert_ne!(owners[&true], owners[&false]);
    assert_eq!(actual_total, 2 * if first == 0 { 112 } else { 48 });
    f::json(
        label,
        serde_json::json!({"actual_blocks_and_descriptors":facts,
        "actual_texture_bytes":actual_total,"status":f::status(renderer)}),
    );
    sampling::verify(renderer, context, first, &format!("{label}-sampling"));
}
pub(super) fn read(
    texture: &wgpu::Texture,
    level: u32,
    extent: [u32; 2],
    context: &Arc<GpuContext>,
) -> Vec<u8> {
    let device = context.device();
    let width = extent[0].div_ceil(4);
    let rows = extent[1].div_ceil(4);
    let row_bytes = width * 16;
    let stride = row_bytes.div_ceil(256) * 256;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("E54 block-row readback"),
        size: u64::from(stride) * u64::from(rows),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: level,
            origin: Default::default(),
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(stride),
                rows_per_image: Some(rows),
            },
        },
        wgpu::Extent3d {
            width: width * 4,
            height: rows * 4,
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
        .flat_map(|row| row[..row_bytes as usize].iter().copied())
        .collect();
    buffer.unmap();
    result
}
