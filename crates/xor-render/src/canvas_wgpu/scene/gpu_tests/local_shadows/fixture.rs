//! 同一真实PBR接收面与隐藏投影物体；所有六面都有几何，不靠清除色。
use super::*;
use crate::canvas_scene::EnvironmentMode;
pub(super) const EXTENT: [u32; 2] = [96, 96];
/// 延迟提交仍走原共同帧，取消时保持真实回执与资源寿命语义。
pub(super) struct Pending {
    frame: xor_gpu::GpuFrameEncoder,
    output: wgpu::Texture,
    hdr: Option<wgpu::Texture>,
}
impl Pending {
    pub(super) fn submit(
        self,
        ctx: &Arc<GpuContext>,
    ) -> super::super::target_budget::support::Capture {
        ctx.submit_frame(self.frame.finish()).unwrap();
        let read = |texture: &wgpu::Texture, bytes| {
            super::super::target_budget::support::read(texture, bytes, ctx.device(), ctx.queue())
        };
        super::super::target_budget::support::Capture {
            output: read(&self.output, 4),
            hdr: self.hdr.map_or_else(Vec::new, |texture| read(&texture, 8)),
        }
    }
}
pub(super) fn data() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let vertices = [[-3., -3., 0.], [3., -3., 0.], [3., 3., 0.], [-3., 3., 0.]].map(|position| {
        RenderMeshVertex {
            position,
            normal: [0., 0., 1.],
            uv: [0.5; 2],
            tangent: [1., 0., 0., 1.],
        }
    });
    let mut receiver = CanvasSceneObject::new("local-receiver", CanvasSceneShape::Plane);
    receiver.mesh_asset = Some("local-receiver-mesh".into());
    receiver.cast_shadows = false;
    receiver.material.inline_surface.roughness = 0.6;
    let mut objects = vec![receiver];
    for (i, d) in [
        [1., 0., 0.],
        [-1., 0., 0.],
        [0., 1., 0.],
        [0., -1., 0.],
        [0., 0., 1.],
        [0., 0., -1.],
    ]
    .into_iter()
    .enumerate()
    {
        let mut o =
            CanvasSceneObject::new(format!("local-hidden-face-{i}"), CanvasSceneShape::Cube);
        o.position = [d[0], d[1], 2.0 + d[2]];
        o.scale = [0.25; 3];
        o.visible = false;
        o.shadow_caster_policy = CanvasShadowCasterPolicy::CastWhenHidden;
        if i == 4 {
            o.material.inline_surface.alpha_mode = RenderAlphaMode::Mask;
            o.material.inline_surface.alpha_cutoff = 0.5;
        }
        objects.push(o);
    }
    let mut point = CanvasSceneLight::new("local-point", CanvasLightKind::Point);
    point.position = [0., 0., 2.];
    point.range = 8.;
    point.intensity = 800.;
    point.local_shadow.enabled = true;
    point.local_shadow.resolution = 128;
    let mut spot = point.clone();
    spot.id = "local-spot".into();
    spot.kind = CanvasLightKind::Spot;
    spot.direction = [0., 0., -1.];
    spot.spot_outer_angle_degrees = 40.;
    spot.intensity = 600.;
    let scene = CanvasSceneSnapshot {
        terrain_bindings: Vec::new(),
        particle_emitters: Vec::new(),
        objects,
        lights: vec![point, spot],
        camera: Some(CanvasSceneCamera {
            position: [0., 0., 6.],
            target: Some([0.; 3]),
            up: Some([0., 1., 0.]),
            rotation_degrees: [0.; 3],
            cull_mask: crate::canvas_scene::CanvasLayerMask::ALL,
            projection: CanvasProjection::Orthographic {
                vertical_size: 6.,
                near: 0.1,
                far: 20.,
            },
        }),
        hlod_groups: Default::default(),
        reflection_probes: Default::default(),
        environment: crate::canvas_scene::CanvasSceneEnvironment {
            mode: EnvironmentMode::Disabled,
            ..Default::default()
        },
    };
    let assets = RenderAssetSnapshot {
        meshes: vec![RenderMeshAsset {
            animation: None,
            key: "local-receiver-mesh".into(),
            revision: 1,
            uv1: None,
            vertices: vertices.to_vec().into(),
            indices: vec![0, 1, 2, 0, 2, 3].into(),
            submeshes: vec![RenderSubmesh {
                primitive: Default::default(),
                volume_transform: None,
                uv1_available: false,
                tangent_tex_coord: 0,
                edge_indices: None,
                index_start: 0,
                index_count: 6,
                material_slot: 0,
                default_material: None,
            }],
        }],
        ..Default::default()
    };
    (scene, assets)
}
pub(super) fn renderer(
    ctx: &Arc<GpuContext>,
    s: &CanvasSceneSnapshot,
    a: &RenderAssetSnapshot,
    attributes: bool,
    limit: u64,
) -> WgpuCanvasRenderer {
    let config = ProductionRendererConfig {
        gpu_visibility: !attributes,
        gpu_spatial_visibility: false,
        gpu_mesh_lod: false,
        gpu_multi_draw: false,
        gpu_local_lights: false,
        gpu_environment_ibl: false,
        target_budget_bytes: limit,
        shadow_quality: ShadowQuality::Disabled,
        default_directional_light_when_empty: false,
        bloom: BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut r = WgpuCanvasRenderer::try_with_context(ctx, FORMAT, 1, config).unwrap();
    r.set_gizmo_mode(CanvasGizmoMode::Hidden);
    r.set_display_style(CanvasDisplayStyle::Shaded);
    r.set_assets(a);
    r.set_scene(s);
    r
}
pub(super) fn encode(
    r: &mut WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
) -> Result<Pending, CanvasRenderError> {
    let output = super::super::target_budget::support::texture(ctx.device(), FORMAT, EXTENT);
    let view = output.create_view(&Default::default());
    let mut frame = ctx.create_frame_encoder(Some("E82 实际局部阴影共同帧"));
    r.render_frame(
        &mut frame,
        crate::canvas_wgpu::WgpuCanvasAttachments {
            color_view: &view,
            resolve_target: None,
            format: FORMAT,
            width: EXTENT[0],
            height: EXTENT[1],
            sample_count: 1,
        },
        requests,
    )?;
    let mut p = Pending {
        frame,
        output,
        hdr: None,
    };
    if !requests.is_empty() {
        p.hdr = Some(super::super::target_budget::probe::draw(
            ctx.device(),
            p.frame.encoder_mut(),
            &r.scene.targets.as_ref().unwrap().hdr,
            EXTENT,
            false,
        ));
    }
    Ok(p)
}
pub(super) fn draw(
    r: &mut WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
) -> super::super::target_budget::support::Capture {
    encode(
        r,
        ctx,
        &[super::super::target_budget::support::request(EXTENT)],
    )
    .unwrap()
    .submit(ctx)
}
pub(super) fn settle(r: &mut WgpuCanvasRenderer, ctx: &Arc<GpuContext>) {
    super::super::target_budget::support::wait(ctx.device());
    drop(r.upload_pool.begin(ctx.device()).unwrap());
}
