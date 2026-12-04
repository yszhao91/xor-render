//! 同场景/HDR/TAA真实主入口，未向Shader提供伪存活结果。
use super::*;
pub(super) fn scene() -> CanvasSceneSnapshot {
    CanvasSceneSnapshot {
        particle_emitters: vec![CanvasParticleEmitter {
            id: "emitter".into(),
            position: [0.; 3],
            rotation_degrees: [0.; 3],
            scale: [1.; 3],
            layers: CanvasLayerMask::ALL,
            parameters: CanvasParticleParameters {
                capacity: 128,
                seed: 42,
                emission_rate: 120.,
                lifetime: 2.,
                speed: 1.,
                spread_radians: 0.,
                gravity: [0.; 3],
                size: 0.8,
                color: [4., 1., 0.5, 1.],
                soft_distance: 0.2,
                playing: true,
            },
        }],
        camera: Some(CanvasSceneCamera {
            cull_mask: CanvasLayerMask::ALL,
            position: [0., 0., 4.],
            rotation_degrees: [0.; 3],
            target: Some([0.; 3]),
            up: None,
            projection: CanvasProjection::Orthographic {
                vertical_size: 4.,
                near: 0.1,
                far: 10.,
            },
        }),
        environment: crate::canvas_scene::CanvasSceneEnvironment {
            mode: EnvironmentMode::Disabled,
            ..Default::default()
        },
        ..Default::default()
    }
}
pub(super) fn renderer(
    context: &Arc<xor_gpu::GpuContext>,
    samples: SceneMsaaMode,
) -> WgpuCanvasRenderer {
    let config = ProductionRendererConfig {
        scene_msaa: samples,
        temporal_aa: TemporalAaMode::Taa,
        gpu_environment_ibl: false,
        gpu_visibility: false,
        gpu_mesh_lod: false,
        gpu_local_lights: false,
        default_directional_light_when_empty: false,
        shadow_quality: ShadowQuality::Disabled,
        scene_table_budget_bytes: 256 * 1024,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut renderer = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_scene(&scene());
    renderer
}
pub(super) fn request() -> RenderCanvasRequest {
    RenderCanvasRequest {
        id: "particle".into(),
        rect: PhysicalCanvasRect::new(0, 0, 64, 64),
        profile: RenderCanvasProfile::Game,
        clear_color: [0., 0., 0., 1.],
        view_camera: None,
        auxiliary_outputs: Default::default(),
    }
}
pub(super) struct Pending {
    pub frame: xor_gpu::GpuFrameEncoder,
    pub output: wgpu::Texture,
    pub hdr: wgpu::Texture,
    pub reactive: wgpu::Texture,
    pub particles: (
        wgpu::Buffer,
        crate::canvas_wgpu::resource_budget::ResourceLease,
    ),
    pub args: wgpu::Buffer,
    pub live: wgpu::Buffer,
}
pub(super) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    time: f64,
) -> Pending {
    renderer.set_simulation_time_seconds(time).unwrap();
    let device = context.device();
    let output = super::super::target_budget::support::texture(device, FORMAT, EXTENT);
    let view = output.create_view(&Default::default());
    let mut frame = context.create_frame_encoder(Some("E98 actual GPU particle frame"));
    renderer
        .render_frame(
            &mut frame,
            WgpuCanvasAttachments {
                color_view: &view,
                resolve_target: None,
                format: FORMAT,
                width: 64,
                height: 64,
                sample_count: 1,
            },
            &[request()],
        )
        .unwrap();
    let buffers = renderer.scene.particles.test_current_buffers().unwrap();
    let particles = (buffers[1].0.clone(), buffers[1].1.clone());
    let graph = renderer.scene.graph.particle_layout();
    assert_eq!(graph.emitters[0].buffers[1].allocation_id, particles.1.id());
    assert_eq!(
        graph.emitters[0].buffers[1].logical_bytes,
        particles.1.bytes()
    );
    let args = buffers[3].0.clone();
    let live = buffers[2].0.clone();
    let targets = renderer.scene.targets.as_ref().unwrap();
    let hdr = super::super::target_budget::probe::draw(
        device,
        frame.encoder_mut(),
        &targets.hdr,
        EXTENT,
        false,
    );
    let reactive = io::copy_texture(
        device,
        frame.encoder_mut(),
        targets.reactive_texture().unwrap(),
    );
    Pending {
        frame,
        output,
        hdr,
        reactive,
        particles,
        args,
        live,
    }
}
