//! 只有CPU计划和暂存准入通过后才创建实际纹理；fallback在初始化阶段使用同一描述。
use super::{cache::Revision, resident::ResidentTextureLayout, GpuTexture};
use crate::canvas_wgpu::resource_budget::ResourceLease;

pub(super) fn create(
    device: &wgpu::Device,
    label: &str,
    layout: ResidentTextureLayout,
    revision: Revision,
    lease: ResourceLease,
) -> GpuTexture {
    assert_eq!(
        lease.bytes(),
        layout.logical_bytes,
        "实际分配必须使用等额纹理凭证"
    );
    let [width, height] = layout.extent;
    assert_eq!(
        revision.extent, layout.extent,
        "实际尾描述与已准入修订必须一致"
    );
    assert_eq!(revision.mip_count, layout.mip_count as usize);
    assert_eq!(revision.format, layout.format);
    assert_eq!(
        revision.derived_payload_digest.is_some(),
        matches!(
            layout.format,
            wgpu::TextureFormat::Bc7RgbaUnorm | wgpu::TextureFormat::Bc7RgbaUnormSrgb
        )
    );
    let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
    // 专项回读实际mip payload；发布用途保持原有sample/copy-dst合同。
    #[cfg(test)]
    let usage = usage | wgpu::TextureUsages::COPY_SRC;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: layout.mip_count,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: layout.format,
        usage,
        view_formats: &[],
    });
    GpuTexture {
        view: texture.create_view(&wgpu::TextureViewDescriptor::default()),
        texture,
        revision,
        lease,
        physical: None,
        mip_sources: None,
    }
}
