//! 用生产表面与后处理管线写可回读附件；不在生产资源上添加COPY_SRC。
use super::super::targets::FrameTargets;
use super::*;
use crate::canvas_wgpu::uploads::FrameUploadPool;

pub(super) struct Capture {
    pub hdr: Vec<u8>,
    pub bloom: Vec<u8>,
    pub final_image: Vec<u8>,
    pub depth: Vec<u8>,
}
fn texture(device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("independent production HDR readback"),
        size: wgpu::Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}
pub(super) fn capture(
    renderer: &WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    config: ProductionRendererConfig,
) -> Capture {
    let scene = &renderer.scene;
    let hdr = texture(device, wgpu::TextureFormat::Rgba16Float);
    let bloom_a = texture(device, wgpu::TextureFormat::Rgba16Float);
    let bloom_b = texture(device, wgpu::TextureFormat::Rgba16Float);
    let final_image = texture(device, FORMAT);
    let depth = texture(device, wgpu::TextureFormat::Depth32Float);
    let output = final_image.create_view(&Default::default());
    let mut targets = FrameTargets::new_probe_targets(device, 64, 64);
    targets.hdr = hdr.create_view(&Default::default());
    targets.depth = depth.create_view(&Default::default());
    targets.bloom_a = bloom_a.create_view(&Default::default());
    targets.bloom_b = bloom_b.create_view(&Default::default());
    let bindings = scene.post.bindings(device, &targets);
    let requests = [RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        view_camera: None,
        id: "HDR numerical probe".into(),
        rect: PhysicalCanvasRect::new(0, 0, 64, 64),
        profile: RenderCanvasProfile::Scene3D,
        clear_color: [0.0, 0.0, 0.0, 1.0],
    }];
    let views = super::view_plan::resolve(renderer, &requests, [64, 64]);
    let mut pool = FrameUploadPool::new(device, 65536, 8);
    let mut uploads = pool.begin(device).unwrap();
    uploads.prepare(device, 256).unwrap();
    let mut encoder = device.create_command_encoder(&Default::default());
    scene.post.update(
        &mut encoder,
        &mut uploads,
        config.sanitized(),
        [64, 64],
        &views,
        &Default::default(),
    );
    scene.draw_hdr(
        &mut encoder,
        &mut uploads,
        &targets,
        &views,
        CanvasDisplayStyle::Shaded,
        Default::default(),
    );
    if config.bloom.enabled {
        for pass in [
            ProductionPass::BloomExtract,
            ProductionPass::BloomBlurHorizontal,
            ProductionPass::BloomBlurVertical,
        ] {
            scene.post.bloom_pass(
                &mut encoder,
                &mut uploads,
                &targets,
                &bindings,
                &views,
                pass,
            );
        }
    }
    scene.post.tonemap(
        &mut WgpuCanvasTarget {
            device,
            queue,
            encoder: &mut encoder,
            color_view: &output,
            resolve_target: None,
            format: FORMAT,
            width: 64,
            height: 64,
            sample_count: 1,
        },
        &mut uploads,
        &bindings,
        &views,
    );
    uploads.finish(&mut encoder);
    queue.submit([encoder.finish()]);
    Capture {
        hdr: super::image::bytes(&hdr, device, queue, 8),
        bloom: super::image::bytes(&bloom_a, device, queue, 8),
        final_image: super::image::pixels(&final_image, device, queue),
        depth: super::image::bytes(&depth, device, queue, 4),
    }
}

// IEEE754 binary16独立解码，不借助生产Shader或其后处理函数。
pub(super) fn half(bits: u16) -> f64 {
    let sign = if bits & 0x8000 == 0 { 1.0 } else { -1.0 };
    let exponent = (bits >> 10) & 31;
    let fraction = f64::from(bits & 1023);
    match exponent {
        0 => sign * fraction * 2.0_f64.powi(-24),
        31 => {
            if fraction == 0.0 {
                sign * f64::INFINITY
            } else {
                f64::NAN
            }
        }
        _ => sign * (1.0 + fraction / 1024.0) * 2.0_f64.powi(i32::from(exponent) - 15),
    }
}
pub(super) fn pixel(bytes: &[u8], index: usize) -> [f64; 4] {
    std::array::from_fn(|i| {
        let offset = index * 8 + i * 2;
        half(u16::from_le_bytes([bytes[offset], bytes[offset + 1]]))
    })
}
