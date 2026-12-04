//! 复用实际生产mesh/对象表/Shader/VP；不造AABB遮挡体或CPU可见列表。
use super::*;
use crate::canvas_wgpu::{
    scene::{pipeline, targets::FrameTargets},
    uploads::FrameUploadPool,
};

/// 实际录制返回值留到图像原件保存后验证，不能在首失败前丢失附件/ABI证据。
#[derive(Debug)]
pub(super) struct EncodedWork {
    selection: u32,
    depth_draws: u32,
    pyramid: u32,
    uploaded_bytes: u64,
}

impl EncodedWork {
    pub(super) fn assert_actual(&self) {
        assert_eq!(self.selection, 2);
        assert!(self.depth_draws > 0);
        assert!(self.pyramid > 0);
        assert_eq!(
            self.uploaded_bytes, 0,
            "producer常量mapped初始化，不伪造Copy journal"
        );
    }
}

pub(super) fn renderer(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    extent: [u32; 2],
) -> WgpuCanvasRenderer {
    let config = ProductionRendererConfig {
        gpu_visibility: false,
        gpu_local_lights: false,
        shadow_quality: ShadowQuality::Disabled,
        ..Default::default()
    };
    let mut renderer = WgpuCanvasRenderer::with_config(device, FORMAT, 1, config);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    let (snapshot, assets) = super::super::hdr_numerics::fixture();
    renderer.set_assets(&assets);
    renderer.set_scene(&snapshot);
    let output = texture(device, extent, FORMAT);
    let view = output.create_view(&Default::default());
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
                width: extent[0],
                height: extent[1],
                sample_count: 1,
            },
            &[request(extent)],
        )
        .unwrap();
    queue.submit([encoder.finish()]);
    readback::wait(device);
    assert!(
        renderer.scene.pipelines.storage_instances,
        "本GPU专项不可静默跳过Storage路径"
    );
    renderer
}

pub(super) fn request(extent: [u32; 2]) -> RenderCanvasRequest {
    RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        view_camera: None,
        id: "M1当前真实深度".into(),
        rect: PhysicalCanvasRect::new(0, 0, extent[0], extent[1]),
        profile: RenderCanvasProfile::Scene3D,
        clear_color: [0.0, 0.0, 0.0, 1.0],
    }
}

pub(super) fn plan(
    state: &OcclusionProducer,
    renderer: &WgpuCanvasRenderer,
    device: &wgpu::Device,
    extent: [u32; 2],
    revision: u64,
) -> Result<OcclusionFramePlan, OcclusionProducerError> {
    let scene = &renderer.scene;
    let buffers = scene.instance_buffers.storage_buffers().unwrap();
    state.plan(
        &device.limits(),
        device.features(),
        OcclusionPlanInputs {
            enabled: true,
            display_style: renderer.display_style(),
            storage_instances: scene.pipelines.storage_instances,
            mesh_revision: revision,
            mesh: &scene.mesh,
            geometry_capacities: scene.geometry_pages.capacities(),
            extent,
            views: &[OcclusionViewDesc {
                slot: 0,
                rect: [0, 0, extent[0], extent[1]],
            }],
            capacities: SeedInputCapacities {
                transforms: buffers[0].size(),
                appearances: buffers[1].size(),
                references: buffers[2].size(),
                metadata: buffers[3].size(),
                materials: scene.instance_buffers.material_buffer().unwrap().size(),
            },
        },
    )
}

pub(super) fn commit(
    state: &mut OcclusionProducer,
    renderer: &WgpuCanvasRenderer,
    device: &wgpu::Device,
    plan: OcclusionFramePlan,
) {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("同源Scene位置和M1 seed入口"),
        source: wgpu::ShaderSource::Wgsl(pipeline::shader_source(true).into()),
    });
    if plan.has_render_work() {
        let candidate = state.stage_new_program(
            device,
            ScenePipelineInputs {
                shader: &shader,
                scene_layout: &renderer.scene.pipelines.uniform_layout,
            },
        );
        state.publish_program(candidate);
    }
    state.commit(
        device,
        plan,
        ScenePipelineInputs {
            shader: &shader,
            scene_layout: &renderer.scene.pipelines.uniform_layout,
        },
    );
}

pub(super) fn encode(
    state: &mut OcclusionProducer,
    renderer: &WgpuCanvasRenderer,
    device: &wgpu::Device,
    pool: &mut FrameUploadPool,
    main_extent: Option<[u32; 2]>,
) -> (wgpu::CommandEncoder, Option<wgpu::Texture>, EncodedWork) {
    let scene = &renderer.scene;
    let buffers = scene.instance_buffers.storage_buffers().unwrap();
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut uploads = pool.begin(device).unwrap();
    let selection = state.encode_selection(
        device,
        &mut encoder,
        &mut uploads,
        SeedInputBuffers {
            transforms: buffers[0],
            appearances: buffers[1],
            references: buffers[2],
            metadata: buffers[3],
            materials: scene.instance_buffers.material_buffer().unwrap(),
            read_leases: [
                scene.instance_buffers.storage_leases().unwrap()[2],
                scene.instance_buffers.storage_leases().unwrap()[3],
                scene.instance_buffers.material_lease().unwrap(),
            ],
        },
        None,
    );
    let depth_draws = state.encode_depth(
        &mut encoder,
        &mut uploads,
        0,
        scene.light_binding(0),
        0,
        &scene.geometry_pages,
        None,
    );
    let pyramid = state.encode_pyramid(&mut encoder, &mut uploads, 0, None);
    let depth = main_extent.map(|extent| {
        let mut targets = FrameTargets::new_probe_targets(device, extent[0], extent[1]);
        // 只给主图独立参考附件加readback usage；真实producer输入/输出从不替换。
        let depth = texture(device, extent, wgpu::TextureFormat::Depth32Float);
        targets.depth = depth.create_view(&Default::default());
        let views = super::super::view_plan::resolve(renderer, &[request(extent)], extent);
        scene.draw_hdr(
            &mut encoder,
            &mut uploads,
            &targets,
            &views,
            CanvasDisplayStyle::Shaded,
            Default::default(),
        );
        depth
    });
    let work = EncodedWork {
        selection,
        depth_draws,
        pyramid,
        uploaded_bytes: uploads.bytes,
    };
    uploads.finish(&mut encoder);
    (encoder, depth, work)
}

pub(super) fn texture(
    device: &wgpu::Device,
    extent: [u32; 2],
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("M1独立主图参考/宿主输出"),
        size: wgpu::Extent3d {
            width: extent[0],
            height: extent[1],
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
