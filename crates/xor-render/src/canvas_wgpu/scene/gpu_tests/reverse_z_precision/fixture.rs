//! 固定真实几何/作者相机；没有另一个产品Renderer或材质Shader。
use super::*;
use std::sync::Arc;
pub(super) const EXTENT: [u32; 2] = [64, 64];
pub(super) const NEAR: f32 = 0.125;
pub(super) const FAR: f32 = 1_048_576.0;
pub(super) const DISTANCES: [f32; 2] = [10_000.0, 10_000.0 + 1.0 / 128.0];

pub(super) fn scene(distances: &[f32]) -> CanvasSceneSnapshot {
    let mut scene = CanvasSceneSnapshot {
        camera: Some(CanvasSceneCamera {
            position: [0.0; 3],
            target: Some([0.0, 0.0, -1.0]),
            up: Some([0.0, 1.0, 0.0]),
            projection: CanvasProjection::Perspective {
                vertical_fov_degrees: 60.0,
                near: NEAR,
                far: FAR,
            },
            rotation_degrees: [0.0; 3],
            cull_mask: CanvasLayerMask::ALL,
        }),
        ..Default::default()
    };
    scene.environment.mode = EnvironmentMode::Disabled;
    for (index, distance) in distances.iter().enumerate() {
        let mut object = CanvasSceneObject::new(
            if index == 0 {
                "near-surface"
            } else {
                "far-surface"
            },
            CanvasSceneShape::Plane,
        );
        object.mesh_asset = Some("fine".into());
        object.position[2] = -*distance;
        object.scale = [FAR * 0.6, FAR * 0.6, 1.0];
        object.cast_shadows = false;
        object.material.inline_surface.base_color = [0.0, 0.0, 0.0, 1.0];
        object.material.inline_surface.emissive_color = if index == 0 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 0.0, 1.0]
        };
        object.material.inline_surface.emissive_strength = 3.0;
        scene.objects.push(object);
    }
    scene
}

pub(super) fn renderer(
    context: &Arc<xor_gpu::GpuContext>,
    samples: SceneMsaaMode,
) -> WgpuCanvasRenderer {
    let mut renderer = WgpuCanvasRenderer::try_with_context(
        context,
        FORMAT,
        1,
        ProductionRendererConfig {
            scene_msaa: samples,
            gpu_visibility: false,
            gpu_spatial_visibility: false,
            gpu_mesh_lod: false,
            gpu_multi_draw: false,
            gpu_environment_ibl: false,
            gpu_local_lights: false,
            shadow_quality: ShadowQuality::Disabled,
            default_directional_light_when_empty: false,
            bloom: crate::production::BloomConfig {
                enabled: false,
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .unwrap();
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
    renderer.set_assets(&surface::fixture::scene_assets().1);
    renderer
}

pub(super) fn capture(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    scene: &CanvasSceneSnapshot,
    label: &str,
) -> surface::CapturedFrame {
    renderer.set_scene(scene);
    let request = RenderCanvasRequest {
        id: "reverse-precision".into(),
        rect: PhysicalCanvasRect::new(0, 0, EXTENT[0], EXTENT[1]),
        profile: RenderCanvasProfile::Game,
        clear_color: [0.0, 0.0, 0.0, 1.0],
        auxiliary_outputs: surface::ALL,
        view_camera: Some(RenderViewCamera {
            camera: scene.camera.unwrap(),
            cut_revision: 1,
            visibility_distance: Default::default(),
        }),
    };
    surface::submit(
        surface::encode(renderer, context, EXTENT, &[request]).unwrap(),
        context,
        label,
    )
}

pub(super) fn depth(capture: &surface::CapturedFrame) -> f32 {
    capture.1[0].1[(EXTENT[1] / 2 * EXTENT[0] + EXTENT[0] / 2) as usize]
}
