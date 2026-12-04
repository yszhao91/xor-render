//! 主附件与独立阴影逐Texture描述符及固定Uniform的真实容量oracle。
use super::*;
use crate::canvas_wgpu::scene::targets::FrameTargetLayout;

pub(super) fn check_descriptors(
    renderer: &WgpuCanvasRenderer,
    device: &wgpu::Device,
    extent: [u32; 2],
    current: u64,
    live: u64,
) {
    let targets = renderer.scene.targets.as_ref().unwrap();
    let shadow = renderer.scene.shadow_families.family_for_view(0);
    let fixed = uniform_bytes(renderer) + 4 * 1024 * 1024;
    let color = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    let roles = [
        (
            &targets.hdr,
            extent,
            wgpu::TextureFormat::Rgba16Float,
            color,
            8_u64,
        ),
        (
            &targets.depth,
            extent,
            wgpu::TextureFormat::Depth32Float,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
            4,
        ),
        (
            &targets.bloom_a,
            extent,
            wgpu::TextureFormat::Rgba16Float,
            color,
            8,
        ),
        (
            &targets.bloom_b,
            extent,
            wgpu::TextureFormat::Rgba16Float,
            color,
            8,
        ),
        (
            shadow.view,
            [1024, 1024],
            wgpu::TextureFormat::Depth32Float,
            color,
            4,
        ),
    ];
    let textures = roles
        .iter()
        .map(|(view, ..)| view.texture().clone())
        .collect::<Vec<_>>();
    assert_eq!(
        distinct_texture_count(&textures),
        5,
        "真正五张不同Texture，不能只信自报allocation数"
    );
    let mut actual_sum = 0;
    for (view, [width, height], format, usage, per_texel) in roles {
        let texture = view.texture();
        assert_eq!(
            texture.size(),
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1
            }
        );
        assert_eq!(texture.format(), format);
        assert_eq!(texture.usage(), usage);
        assert_eq!(texture.dimension(), wgpu::TextureDimension::D2);
        assert_eq!((texture.mip_level_count(), texture.sample_count()), (1, 1));
        actual_sum += u64::from(texture.width()) * u64::from(texture.height()) * per_texel;
    }
    assert_eq!(actual_sum, oracle(extent) + 4 * 1024 * 1024);
    assert_eq!(actual_sum, current + 4 * 1024 * 1024);
    assert_eq!(targets.logical_bytes(), current);
    assert_eq!(targets.resource_count(), 4);
    assert!(!targets.bloom_fallback_shared());
    assert_eq!(shadow.resolution, 1024);
    let layout = FrameTargetLayout::new(&device.limits(), extent, true).unwrap();
    assert_eq!(layout.logical_bytes(), current);
    assert_eq!(layout.resource_count(), 4);
    let memory = renderer.diagnostics().frame_target_memory;
    assert!(memory.recorded);
    assert_eq!(
        (
            memory.current_capacity_bytes,
            memory.live_capacity_bytes,
            memory.retained_capacity_bytes,
            memory.resource_count
        ),
        (fixed + current, fixed + live, live - current, 5)
    );
    assert!(!memory.bloom_fallback_shared);
    assert_eq!(renderer.scene.target_budget.used_bytes(), fixed + live);
}
