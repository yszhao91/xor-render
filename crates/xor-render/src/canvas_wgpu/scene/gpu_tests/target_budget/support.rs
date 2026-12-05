//! 只装配宿主输出和真实render；内部附件从不替换为测试纹理。
use super::*;
mod io;
mod observers;
pub(in crate::canvas_wgpu::scene::gpu_tests) use io::{read, texture, wait};
pub(in crate::canvas_wgpu::scene::gpu_tests) use observers::{
    distinct_texture_count, target_bindings, target_handles, uniform_bytes, uniform_capacity,
    TargetBindings, TargetHandles,
};

pub(in crate::canvas_wgpu::scene::gpu_tests) struct Pending {
    pub encoder: wgpu::CommandEncoder,
    pub output: wgpu::Texture,
    pub hdr: Option<wgpu::Texture>,
}

#[derive(Debug, PartialEq, Eq)]
pub(in crate::canvas_wgpu::scene::gpu_tests) struct Capture {
    pub output: Vec<u8>,
    pub hdr: Vec<u8>,
}

impl Pending {
    pub fn submit(self, device: &wgpu::Device, queue: &wgpu::Queue) -> Capture {
        queue.submit([self.encoder.finish()]);
        Capture {
            output: read(&self.output, 4, device, queue),
            hdr: self
                .hdr
                .map_or_else(Vec::new, |hdr| read(&hdr, 8, device, queue)),
        }
    }
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn config(limit: u64) -> ProductionRendererConfig {
    let mut config = super::super::texture_uploads::config();
    config.target_budget_bytes = limit;
    config
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn renderer(
    device: &wgpu::Device,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    limit: u64,
) -> WgpuCanvasRenderer {
    let mut renderer = WgpuCanvasRenderer::with_config(device, FORMAT, 1, config(limit));
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    renderer
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn request(extent: [u32; 2]) -> RenderCanvasRequest {
    RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        view_camera: None,
        id: "生产附件专项".into(),
        rect: PhysicalCanvasRect::new(0, 0, extent[0], extent[1]),
        profile: RenderCanvasProfile::Scene3D,
        clear_color: [0.0, 0.0, 0.0, 1.0],
    }
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    extent: [u32; 2],
) -> Result<Pending, CanvasRenderError> {
    let mut pending = encode_requests(renderer, device, queue, extent, extent, &[request(extent)])?;
    // 同encoder立即捕获当帧真正HDR，延迟提交不受下一帧改写缓存影响。
    let targets = renderer.scene.targets.as_ref().unwrap();
    pending.hdr = Some(super::probe::draw(
        device,
        &mut pending.encoder,
        &targets.hdr,
        extent,
        false,
    ));
    Ok(pending)
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn encode_requests(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    output_extent: [u32; 2],
    metadata_extent: [u32; 2],
    requests: &[RenderCanvasRequest],
) -> Result<Pending, CanvasRenderError> {
    let output = texture(device, FORMAT, output_extent);
    let view = output.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    renderer.render(
        WgpuCanvasTarget {
            device,
            queue,
            encoder: &mut encoder,
            color_view: &view,
            resolve_target: None,
            format: FORMAT,
            width: metadata_extent[0],
            height: metadata_extent[1],
            sample_count: 1,
        },
        requests,
    )?;
    // 特殊空clip/无效metadata入口不得因测试采样而额外消费旧targets。
    Ok(Pending {
        encoder,
        output,
        hdr: None,
    })
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn fresh(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    extent: [u32; 2],
) -> Capture {
    let mut renderer = renderer(device, scene, assets, 1024 * 1024 * 1024);
    encode(&mut renderer, device, queue, extent)
        .unwrap()
        .submit(device, queue)
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn compare(
    label: &str,
    actual: &Capture,
    expected: &Capture,
) {
    super::super::image::save(label, "rgba", &actual.output);
    super::super::image::save(label, "rgba16f", &actual.hdr);
    super::super::image::save(&format!("{label}-expected"), "rgba", &expected.output);
    super::super::image::save(&format!("{label}-expected"), "rgba16f", &expected.hdr);
    assert!(
        actual == expected,
        "{label} 实际生产图像偏离fresh：RGBA不同像素/首不同byte={:?}，HDR={:?}；字节长度RGBA={}/{} HDR={}/{}",
        difference(&actual.output, &expected.output, 4),
        difference(&actual.hdr, &expected.hdr, 8),
        actual.output.len(),
        expected.output.len(),
        actual.hdr.len(),
        expected.hdr.len()
    );
    assert!(
        actual
            .hdr
            .as_chunks::<8>()
            .0
            .iter()
            .filter(|pixel| { pixel[..6].iter().any(|byte| *byte != 0) })
            .count()
            > 16,
        "必须真实绘制非零HDR几何"
    );
    for component in actual.hdr.as_chunks::<2>().0 {
        assert!(super::super::hdr_probe::half(u16::from_le_bytes(*component)).is_finite());
    }
}

// 完整逐字节相等要求不变；仅把panic压缩为不同像素数与首个不同byte位置。
fn difference(actual: &[u8], expected: &[u8], pixel_bytes: usize) -> (usize, Option<usize>) {
    let mismatched_pixels = actual
        .chunks(pixel_bytes)
        .zip(expected.chunks(pixel_bytes))
        .filter(|(actual, expected)| actual != expected)
        .count()
        + actual
            .len()
            .div_ceil(pixel_bytes)
            .abs_diff(expected.len().div_ceil(pixel_bytes));
    let first_byte = (0..actual.len().max(expected.len()))
        .find(|index| actual.get(*index) != expected.get(*index));
    (mismatched_pixels, first_byte)
}
