//! 多灯专项共用扁平几何、真实 HDR 回读与可失败的生产帧编码。
use super::*;
use crate::canvas_scene::{CanvasLightKind, CanvasSceneLight};
use crate::canvas_wgpu::CanvasRenderError;
use crate::production::RenderAssetSnapshot;

pub(super) fn config() -> ProductionRendererConfig {
    let mut config = ProductionRendererConfig {
        gpu_visibility: false,
        shadow_quality: ShadowQuality::Disabled,
        gpu_local_lights: true,
        default_directional_light_when_empty: false,
        ..Default::default()
    };
    config.bloom.enabled = false;
    config
}

pub(super) fn fixture(count: usize) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, assets) = super::hdr_numerics::fixture();
    let surface = &mut scene.objects[0].material.inline_surface;
    surface.base_color = [0.65, 0.45, 0.25, 1.0];
    surface.metallic = 0.1;
    surface.roughness = 0.45;
    scene.lights = (0..count)
        .map(|index| {
            let mut light = CanvasSceneLight::new(
                format!("local-{index}"),
                if index % 2 == 0 {
                    CanvasLightKind::Point
                } else {
                    CanvasLightKind::Spot
                },
            );
            light.position = [index as f32 * 0.17 - 0.4, 0.15 - index as f32 * 0.09, 1.2];
            light.direction = [0.0, 0.0, -1.0];
            light.range = 5.0;
            light.spot_outer_angle_degrees = 55.0;
            light.intensity = 900.0 + index as f32 * 80.0;
            light.color = [0.4 + index as f32 * 0.07, 0.7, 0.8 - index as f32 * 0.06];
            light
        })
        .collect();
    (scene, assets)
}

pub(super) fn capture(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    config: ProductionRendererConfig,
    label: &str,
) -> super::hdr_probe::Capture {
    // 先让真实生产图执行 LightUpload→Compute；随后的 production FS 消费相同尺寸目录。
    render_frame(renderer, device, queue);
    let result = super::hdr_probe::capture(renderer, device, queue, config);
    super::image::save(label, "rgba16f", &result.hdr);
    super::image::save(label, "rgba", &result.final_image);
    for component in result.hdr.as_chunks::<2>().0 {
        let value = super::hdr_probe::half(u16::from_le_bytes(*component));
        assert!(
            value.is_finite() && value >= 0.0,
            "{label} 非有限/负 HDR {value}"
        );
    }
    result
}

pub(super) fn half_rounding(bytes: &[u8], pixel: usize, axis: usize) -> f64 {
    let offset = pixel * 8 + axis * 2;
    let exponent = (u16::from_le_bytes([bytes[offset], bytes[offset + 1]]) >> 10) & 31;
    // round-to-nearest 最大半个 binary16 ULP；零与次正规数使用固定间距。
    if exponent == 0 {
        2.0_f64.powi(-25)
    } else {
        2.0_f64.powi(i32::from(exponent) - 26)
    }
}

// 此专项夹具不包含恰好远面几何；0 是背景，远面覆盖须联合 Surface ID 判断。
pub(super) fn covered(depth: &[u8], pixel: usize) -> bool {
    let offset = pixel * 4;
    {
        let value = f32::from_le_bytes(depth[offset..offset + 4].try_into().unwrap());
        value > 0.0 && value <= 1.0
    }
}

pub(super) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Result<(wgpu::Texture, wgpu::CommandEncoder), CanvasRenderError> {
    encode_requests(
        renderer,
        device,
        queue,
        &[RenderCanvasRequest {
            auxiliary_outputs: Default::default(),
            view_camera: None,
            id: "local-lights-contract".into(),
            rect: PhysicalCanvasRect::new(0, 0, 64, 64),
            profile: RenderCanvasProfile::Scene3D,
            clear_color: [0.0, 0.0, 0.0, 1.0],
        }],
    )
}

pub(super) fn encode_requests(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    requests: &[RenderCanvasRequest],
) -> Result<(wgpu::Texture, wgpu::CommandEncoder), CanvasRenderError> {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("local light contract output"),
        size: wgpu::Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    renderer.render(
        WgpuCanvasTarget {
            device,
            queue,
            encoder: &mut encoder,
            color_view: &view,
            resolve_target: None,
            format: FORMAT,
            width: 64,
            height: 64,
            sample_count: 1,
        },
        requests,
    )?;
    Ok((texture, encoder))
}
