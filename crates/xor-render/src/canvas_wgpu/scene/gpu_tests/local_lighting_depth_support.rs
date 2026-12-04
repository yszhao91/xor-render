//! 深度候选专项使用真实生产帧图，只替换测试附件以回读HDR与深度。
use super::super::*;
use crate::canvas_scene::{CanvasLightKind, CanvasProjection, CanvasSceneLight};
use crate::production::{LocalLightingDiagnostics, RenderAssetSnapshot};

#[derive(Debug, PartialEq, Eq)]
pub(in crate::canvas_wgpu::scene::gpu_tests) struct Capture {
    pub hdr: Vec<u8>,
    pub depth: Vec<u8>,
    pub final_image: Vec<u8>,
}

pub(in crate::canvas_wgpu::scene::gpu_tests) struct Readback {
    hdr: wgpu::Texture,
    depth: wgpu::Texture,
    output: wgpu::Texture,
}

pub(in crate::canvas_wgpu::scene::gpu_tests) struct Pending {
    encoder: wgpu::CommandEncoder,
    readback: Readback,
    pub lighting: LocalLightingDiagnostics,
    pub expected_dispatches: u32,
    pub actual_views: u32,
    pub expected_mask_bytes: u64,
}

impl Pending {
    pub(in crate::canvas_wgpu::scene::gpu_tests) fn finish(
        self,
    ) -> (wgpu::CommandBuffer, Readback) {
        (self.encoder.finish(), self.readback)
    }

    pub(in crate::canvas_wgpu::scene::gpu_tests) fn submit(
        self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Capture {
        let (command, readback) = self.finish();
        queue.submit([command]);
        readback.capture(device, queue)
    }
}

impl Readback {
    pub(in crate::canvas_wgpu::scene::gpu_tests) fn capture(
        self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Capture {
        Capture {
            hdr: super::super::image::bytes(&self.hdr, device, queue, 8),
            depth: super::super::image::bytes(&self.depth, device, queue, 4),
            final_image: super::super::image::pixels(&self.output, device, queue),
        }
    }
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn renderer(
    device: &wgpu::Device,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    depth: bool,
) -> WgpuCanvasRenderer {
    let mut config = super::super::local_lighting_support::config();
    config.gpu_local_light_depth = depth;
    let mut renderer = WgpuCanvasRenderer::with_config(device, FORMAT, 1, config);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    renderer
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn fixture(
    count: usize,
    orthographic: bool,
) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, assets) = super::super::local_lighting_support::fixture(0);
    let plane_z = if orthographic { -20_000.0 } else { 0.0 };
    scene.objects[0].position[2] = plane_z;
    let camera = scene.camera.as_mut().unwrap();
    camera.target = Some([0.0, 0.0, plane_z]);
    camera.projection = if orthographic {
        CanvasProjection::Orthographic {
            vertical_size: 2.0,
            near: 0.1,
            far: 100_000.0,
        }
    } else {
        CanvasProjection::Perspective {
            vertical_fov_degrees: 60.0,
            near: 0.1,
            far: 100_000.0,
        }
    };
    let depths = [3.0 - plane_z - 1.5, 12.0, 96.0, 768.0, 8192.0, 50_000.0];
    scene.lights = (0..count)
        .map(|index| {
            let depth = depths[index % depths.len()];
            let mut light = CanvasSceneLight::new(
                format!("depth-light-{index}"),
                if index % 2 == 0 {
                    CanvasLightKind::Point
                } else {
                    CanvasLightKind::Spot
                },
            );
            light.position = [(index % 3) as f32 * 0.08 - 0.08, 0.1, 3.0 - depth];
            light.direction = [0.0, 0.0, -1.0];
            light.range = if index % depths.len() == 0 {
                5.0
            } else {
                depth * 0.1
            };
            light.spot_outer_angle_degrees = 55.0;
            light.color = [0.4, 0.6, 0.8];
            light.intensity = 1200.0 / count as f32;
            // 两个球跨越eye/near；最后一行实际照亮表面，检验32bit词边界。
            if index < 2 {
                light.position = [index as f32 * 0.15, 0.0, 3.05 - index as f32 * 0.15];
                light.range = 3.5;
            }
            if index + 1 == count {
                light.position = [-0.3, 0.1, plane_z + 1.1];
                light.range = 4.0;
            }
            light
        })
        .collect();
    (scene, assets)
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn request(
    id: &str,
    rect: PhysicalCanvasRect,
) -> RenderCanvasRequest {
    RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        view_camera: None,
        id: id.into(),
        rect,
        profile: RenderCanvasProfile::Scene3D,
        clear_color: [0.0, 0.0, 0.0, 1.0],
    }
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn full_view() -> [RenderCanvasRequest; 1] {
    [request("depth-full", PhysicalCanvasRect::new(0, 0, 64, 64))]
}

fn texture(device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("production depth-candidate HDR readback"),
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

pub(in crate::canvas_wgpu::scene::gpu_tests) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    requests: &[RenderCanvasRequest],
) -> Pending {
    let readback = Readback {
        hdr: texture(device, wgpu::TextureFormat::Rgba16Float),
        depth: texture(device, wgpu::TextureFormat::Depth32Float),
        output: texture(device, FORMAT),
    };
    // 每次编码都持有独立可回读附件；延迟提交与取消不能串用另一帧的图像。
    let plan = renderer
        .scene
        .plan_frame_targets(device, &full_view(), [64, 64])
        .unwrap();
    let mut uploads = renderer.upload_pool.begin(device).unwrap();
    renderer
        .scene
        .commit_frame_targets(device, &mut uploads, plan);
    drop(uploads);
    let scene = &mut renderer.scene;
    let targets = scene.targets.as_mut().unwrap();
    targets.hdr = readback.hdr.create_view(&Default::default());
    targets.depth = readback.depth.create_view(&Default::default());
    scene.target_bindings.as_mut().unwrap().post = scene.post.bindings(device, targets);
    let view = readback.output.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    renderer
        .render(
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
        )
        .unwrap();
    Pending {
        encoder,
        readback,
        lighting: renderer.diagnostics().local_lighting,
        actual_views: renderer.scene.local_lighting.views.len() as u32,
        expected_dispatches: renderer.scene.local_lighting.views.len() as u32,
        expected_mask_bytes: renderer
            .scene
            .local_lighting
            .views
            .iter()
            .map(|v| v.mask.size())
            .sum(),
    }
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn assert_depth(
    pending: &Pending,
    count: usize,
    dispatches: u32,
) {
    assert!(pending.lighting.forward_plus && pending.lighting.depth_clustering);
    assert_eq!(pending.lighting.directory_views, 0);
    assert_eq!(pending.lighting.directory_scratch_bytes, 0);
    assert_eq!(pending.lighting.directory_uniform_bytes, 0);
    assert_eq!(pending.lighting.depth_slices, 32);
    assert_eq!(pending.lighting.source_local_lights, count as u32);
    assert_eq!(pending.actual_views, dispatches);
    assert_eq!(
        pending.lighting.compute_dispatches,
        pending.expected_dispatches
    );
    assert_eq!(
        pending.lighting.tile_mask_capacity_bytes,
        pending.expected_mask_bytes
    );
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn compare(label: &str, xy: &Capture, z: &Capture) {
    assert_eq!(xy.hdr, z.hdr, "{label} HDR逐字节不同");
    assert_eq!(xy.depth, z.depth, "{label} 深度逐字节不同");
    assert_eq!(xy.final_image, z.final_image, "{label} 最终颜色逐字节不同");
    let covered = z
        .depth
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|bytes| {
            let value = f32::from_le_bytes(**bytes);
            value > 0.0 && value <= 1.0
        })
        .count();
    assert!(covered >= 100, "{label} 无足够实际几何覆盖：{covered}");
    for component in z.hdr.as_chunks::<2>().0 {
        let value = super::super::hdr_probe::half(u16::from_le_bytes(*component));
        assert!(
            value.is_finite() && value >= 0.0,
            "{label} HDR非法：{value}"
        );
    }
    super::super::image::save(label, "rgba16f", &z.hdr);
    super::super::image::save(label, "depth32f", &z.depth);
    super::super::image::save(label, "rgba", &z.final_image);
}
