//! 原生产fixture与独立dyadic位置参照；不造第二Renderer或CPU历史替代。
use super::*;
use crate::canvas_scene::CanvasDisplayStyle;
pub(super) fn parameters() -> CanvasWindParameters {
    CanvasWindParameters {
        enabled: true,
        direction: [1., 0.],
        amplitude: 0.25,
        root_height: -10.,
        bend_height: 1.,
        frequency_hz: 1.,
        phase_radians: 0.,
    }
}
pub(super) fn scene() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut s, a) = super::super::shared_surface::fixture::scene_assets();
    for o in &mut s.objects {
        o.wind = Some(parameters());
    }
    (s, a)
}
pub(super) fn requests(scene: &CanvasSceneSnapshot, motion: bool) -> Vec<RenderCanvasRequest> {
    vec![RenderCanvasRequest {
        id: "wind-view".into(),
        rect: PhysicalCanvasRect::new(0, 0, EXTENT[0], EXTENT[1]),
        profile: RenderCanvasProfile::Game,
        clear_color: [0., 0., 0., 1.],
        auxiliary_outputs: CanvasAuxiliaryOutputs {
            depth: true,
            normal_roughness: true,
            object_id: true,
            motion_vectors: motion,
        },
        view_camera: Some(RenderViewCamera {
            camera: scene.camera.unwrap(),
            cut_revision: 0,
            visibility_distance: Default::default(),
        }),
    }]
}
pub(super) fn renderer(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    samples: SceneMsaaMode,
    route: u32,
) -> WgpuCanvasRenderer {
    let config = ProductionRendererConfig {
        scene_msaa: samples,
        gpu_visibility: route > 0,
        gpu_spatial_visibility: route == 2,
        gpu_mesh_lod: route == 3,
        gpu_multi_draw: route >= 2,
        gpu_environment_ibl: false,
        gpu_local_lights: false,
        shadow_quality: ShadowQuality::Disabled,
        default_directional_light_when_empty: false,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut r = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    r.set_display_style(CanvasDisplayStyle::Shaded);
    r.set_gizmo_mode(CanvasGizmoMode::Hidden);
    r.set_assets(assets);
    r.set_scene(scene);
    r
}
pub(super) fn draw(
    r: &mut WgpuCanvasRenderer,
    c: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
    label: &str,
) -> capture::Capture {
    capture::submit(capture::encode(r, c, requests).unwrap(), c, label)
}
/// 参照只改变原作者顶点，关闭wind；整数dyadic quarter位移没有采样精度标定。
#[expect(
    clippy::too_many_arguments,
    reason = "独立同源参照保相机、路由、真实原件与唯一证据标签"
)]
pub(super) fn reference(
    c: &Arc<GpuContext>,
    s: &CanvasSceneSnapshot,
    a: &RenderAssetSnapshot,
    samples: SceneMsaaMode,
    q: &[RenderCanvasRequest],
    dx: f32,
    actual: &capture::Capture,
    label: &str,
) {
    let mut s = s.clone();
    for o in &mut s.objects {
        o.wind = None;
    }
    let mut a = a.clone();
    for m in &mut a.meshes {
        let mut v = m.vertices.to_vec();
        for p in &mut v {
            p.position[0] += dx;
        }
        m.vertices = v.into();
    }
    let mut r = renderer(c, &s, &a, samples, 0);
    let mut q = q.to_vec();
    for v in &mut q {
        v.auxiliary_outputs.motion_vectors = false;
    }
    let reference = draw(&mut r, c, &q, label);
    capture::equal_surface(actual, &reference);
}
