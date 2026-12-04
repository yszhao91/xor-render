//! 每个编码帧使用独立HDR/深度/输出附件，延迟提交不会覆盖待对照图像。
use super::super::*;
use crate::{
    canvas_wgpu::{scene::light_tables::LocalLight, CanvasRenderError},
    production::{LocalLightingDiagnostics, RenderAssetSnapshot},
};
use std::hash::{Hash, Hasher};

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Capture {
    hdr: Vec<u8>,
    depth: Vec<u8>,
    output: Vec<u8>,
}

pub(super) struct Readback {
    hdr: wgpu::Texture,
    depth: wgpu::Texture,
    output: wgpu::Texture,
}

pub(super) struct Pending {
    encoder: wgpu::CommandEncoder,
    readback: Readback,
    pub lighting: LocalLightingDiagnostics,
}

impl Pending {
    pub fn finish(self) -> (wgpu::CommandBuffer, Readback) {
        (self.encoder.finish(), self.readback)
    }

    pub fn submit(self, device: &wgpu::Device, queue: &wgpu::Queue) -> Capture {
        let (command, readback) = self.finish();
        queue.submit([command]);
        readback.capture(device, queue)
    }
}

impl Readback {
    pub fn capture(self, device: &wgpu::Device, queue: &wgpu::Queue) -> Capture {
        Capture {
            hdr: super::super::image::bytes(&self.hdr, device, queue, 8),
            depth: super::super::image::bytes(&self.depth, device, queue, 4),
            output: super::super::image::pixels(&self.output, device, queue),
        }
    }
}

pub(super) fn fixture(count: usize) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, assets) = super::super::local_lighting_support::fixture(count);
    // 老六灯fixture颜色随索引变化；容量专项需要所有33/65/129灯均为有限正值。
    for (index, light) in scene.lights.iter_mut().enumerate() {
        light.position = [(index % 8) as f32 * 0.05 - 0.2, 0.1, 1.2];
        light.color = [0.4, 0.6, 0.8];
        light.intensity = 1200.0 / count as f32;
    }
    (scene, assets)
}

pub(super) fn renderer(
    device: &wgpu::Device,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    limit: u64,
) -> WgpuCanvasRenderer {
    let mut config = super::super::local_lighting_support::config();
    config.local_lighting_budget_bytes = limit;
    let mut renderer = WgpuCanvasRenderer::with_config(device, FORMAT, 1, config);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    renderer
}

fn texture(device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("logical resource budget independent frame attachment"),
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

pub(super) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Result<Pending, CanvasRenderError> {
    let readback = Readback {
        hdr: texture(device, wgpu::TextureFormat::Rgba16Float),
        depth: texture(device, wgpu::TextureFormat::Depth32Float),
        output: texture(device, FORMAT),
    };
    let plan = renderer.scene.plan_frame_targets(
        device,
        &[RenderCanvasRequest {
            auxiliary_outputs: Default::default(),
            view_camera: None,
            id: "resource-budget-probe".into(),
            rect: PhysicalCanvasRect::new(0, 0, 64, 64),
            profile: RenderCanvasProfile::Scene3D,
            clear_color: [0.0, 0.0, 0.0, 1.0],
        }],
        [64, 64],
    )?;
    let mut uploads = renderer.upload_pool.begin(device)?;
    renderer
        .scene
        .commit_frame_targets(device, &mut uploads, plan);
    drop(uploads);
    let targets = renderer.scene.targets.as_mut().unwrap();
    targets.hdr = readback.hdr.create_view(&Default::default());
    targets.depth = readback.depth.create_view(&Default::default());
    renderer.scene.target_bindings.as_mut().unwrap().post =
        renderer.scene.post.bindings(device, targets);
    let view = readback.output.create_view(&Default::default());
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
        &[RenderCanvasRequest {
            auxiliary_outputs: Default::default(),
            view_camera: None,
            id: "resource-budget-contract".into(),
            rect: PhysicalCanvasRect::new(0, 0, 64, 64),
            profile: RenderCanvasProfile::Scene3D,
            clear_color: [0.0, 0.0, 0.0, 1.0],
        }],
    )?;
    Ok(Pending {
        encoder,
        readback,
        lighting: renderer.diagnostics().local_lighting,
    })
}

pub(super) fn wait(device: &wgpu::Device) {
    device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
}

pub(super) fn compare(label: &str, actual: &Capture, expected: &Capture) {
    assert_eq!(
        actual, expected,
        "{label} 生产HDR/深度/输出必须与独立参考一致"
    );
    let covered = actual
        .depth
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|bytes| {
            let value = f32::from_le_bytes(**bytes);
            value > 0.0 && value <= 1.0
        })
        .count();
    assert!(covered >= 100);
    for bytes in actual.hdr.as_chunks::<2>().0 {
        let value = super::super::hdr_probe::half(u16::from_le_bytes(*bytes));
        assert!(value.is_finite() && value >= 0.0);
    }
    super::super::image::save(label, "rgba16f", &actual.hdr);
    super::super::image::save(label, "depth32f", &actual.depth);
    super::super::image::save(label, "rgba", &actual.output);
}

#[derive(Debug, PartialEq)]
pub(super) struct CacheSnapshot {
    table_id: u64,
    rows: Vec<LocalLight>,
    views: Vec<(u64, u64)>,
    live: u64,
}

pub(super) fn cache(renderer: &WgpuCanvasRenderer) -> CacheSnapshot {
    let state = &renderer.scene.local_lighting;
    CacheSnapshot {
        table_id: state.table.lease.id(),
        rows: state.table.rows.clone(),
        views: state
            .views
            .iter()
            .map(|view| {
                let mut hash = std::collections::hash_map::DefaultHasher::new();
                view.mask.hash(&mut hash);
                (hash.finish(), view.resident_bytes())
            })
            .collect(),
        live: state.budget.used_bytes(),
    }
}
