//! 原Context/Renderer/Surface输入，不替换生产附件或Shader。
use super::super::*;
use crate::canvas_scene::{CanvasLightKind, CanvasSceneLight};
use crate::canvas_wgpu::CanvasRenderError;
use crate::production::RenderAssetSnapshot;
use crate::{
    canvas::RenderViewCamera,
    canvas_scene::{CanvasGizmoMode, CanvasProjection, CanvasSceneCamera, EnvironmentMode},
    production::{
        RenderMeshAsset, RenderMeshVertex, RenderSubmesh, SceneMsaaMode, ScreenAoMode,
        ScreenAoSettings,
    },
};
use std::sync::Arc;
use xor_gpu::GpuContext;
pub(super) fn config(
    scene_msaa: SceneMsaaMode,
    screen_ao: ScreenAoMode,
    limit: u64,
) -> ProductionRendererConfig {
    ProductionRendererConfig {
        scene_msaa,
        screen_ao,
        screen_ao_settings: ScreenAoSettings {
            radius: 0.8,
            intensity: 2.0,
            bias: 0.015,
        },
        target_budget_bytes: limit,
        gpu_visibility: false,
        gpu_local_lights: false,
        gpu_environment_ibl: false,
        shadow_quality: ShadowQuality::Disabled,
        default_directional_light_when_empty: false,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    }
}
pub(super) fn scene(direct: bool) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let mut floor = CanvasSceneObject::new("floor", CanvasSceneShape::Plane);
    floor.mesh_asset = Some("floor".into());
    floor.cast_shadows = false;
    floor.material.inline_surface.base_color = [0.6, 0.55, 0.45, 1.0];
    floor.material.inline_surface.roughness = 1.0;
    let mut cube = CanvasSceneObject::new("occluder", CanvasSceneShape::Cube);
    // 原Cube局部范围是[-1,1]；顶面0.6须落入半径0.8的实际遮蔽邻域。
    cube.scale = [0.3; 3];
    cube.position = [0.0, 0.0, 0.3];
    cube.cast_shadows = false;
    cube.material.inline_surface.base_color = [0.4, 0.5, 0.6, 1.0];
    cube.material.inline_surface.roughness = 1.0;
    let mut scene = CanvasSceneSnapshot {
        objects: vec![floor, cube],
        camera: Some(CanvasSceneCamera {
            cull_mask: crate::canvas_scene::CanvasLayerMask::default_camera(),
            position: [0., 0., 3.],
            rotation_degrees: [0.; 3],
            target: Some([0.; 3]),
            up: Some([0., 1., 0.]),
            projection: CanvasProjection::Orthographic {
                vertical_size: 2.4,
                near: 0.1,
                far: 10.,
            },
        }),
        ..Default::default()
    };
    scene.environment.mode = if direct {
        EnvironmentMode::Disabled
    } else {
        EnvironmentMode::Preview
    };
    if direct {
        let mut light = CanvasSceneLight::new("direct", CanvasLightKind::Directional);
        light.direction = [0., 0., -1.];
        light.intensity = 15000.;
        scene.lights.push(light);
        for object in &mut scene.objects {
            object.material.inline_surface.emissive_color = [1., 0.25, 0.1];
            object.material.inline_surface.emissive_strength = 1.0;
        }
    }
    let vertices = [[-1., -1., 0.], [1., -1., 0.], [1., 1., 0.], [-1., 1., 0.]].map(|position| {
        RenderMeshVertex {
            position,
            normal: [0., 0., 1.],
            tangent: [1., 0., 0., 1.],
            uv: [0.; 2],
        }
    });
    let assets = RenderAssetSnapshot {
        meshes: vec![RenderMeshAsset {
            animation: None,
            uv1: None,
            key: "floor".into(),
            revision: 1,
            vertices: vertices.into(),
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
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
) -> WgpuCanvasRenderer {
    let mut r = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    r.set_display_style(CanvasDisplayStyle::Shaded);
    r.set_gizmo_mode(CanvasGizmoMode::Hidden);
    r.set_assets(assets);
    r.set_scene(scene);
    r
}
pub(super) fn requests(scene: &CanvasSceneSnapshot, extent: [u32; 2]) -> [RenderCanvasRequest; 2] {
    [RenderCanvasProfile::Game, RenderCanvasProfile::Cad].map(|profile| {
        let x = if profile == RenderCanvasProfile::Cad {
            extent[0] / 2
        } else {
            0
        };
        RenderCanvasRequest {
            id: format!("{profile:?}"),
            profile,
            rect: PhysicalCanvasRect::new(x, 0, extent[0] / 2, extent[1]),
            view_camera: Some(RenderViewCamera {
                camera: scene.camera.unwrap(),
                cut_revision: 0,
                visibility_distance: Default::default(),
            }),
            auxiliary_outputs: Default::default(),
            clear_color: [0., 0., 0., 1.],
        }
    })
}
pub(super) fn encode(
    r: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    extent: [u32; 2],
    requests: &[RenderCanvasRequest],
) -> Result<super::super::scene_msaa::fixture::Pending, CanvasRenderError> {
    super::super::scene_msaa::fixture::encode(
        r,
        context,
        extent,
        requests,
        1,
        true,
        !requests.is_empty(),
    )
}
pub(super) fn region(hdr: &[u8], extent: [u32; 2], left: usize, right: usize) -> Vec<u8> {
    hdr.chunks_exact(extent[0] as usize * 8)
        .flat_map(|row| row[left * 8..right * 8].iter().copied())
        .collect()
}
/// TAA 依赖真实提交回执。主画面和对照画面的 HDR 都随各自的原始生产帧一次提交。
pub(super) fn tracked_hdr(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    extent: [u32; 2],
    requests: &[RenderCanvasRequest],
) -> Vec<u8> {
    use super::super::target_budget::{probe, support};
    let device = context.device();
    let output = support::texture(device, FORMAT, extent);
    let view = output.create_view(&Default::default());
    let mut frame = context.create_frame_encoder(Some("SSAO shared depth comparison"));
    renderer
        .render_frame(
            &mut frame,
            crate::canvas_wgpu::WgpuCanvasAttachments {
                color_view: &view,
                resolve_target: None,
                format: FORMAT,
                width: extent[0],
                height: extent[1],
                sample_count: 1,
            },
            requests,
        )
        .unwrap();
    let hdr = probe::draw(
        device,
        frame.encoder_mut(),
        &renderer.scene.targets.as_ref().unwrap().hdr,
        extent,
        false,
    );
    context.submit_frame(frame.finish()).unwrap();
    support::read(&hdr, 8, device, context.queue())
}
pub(super) fn settle(r: &mut WgpuCanvasRenderer, context: &Arc<GpuContext>) {
    super::super::target_budget::support::wait(context.device());
    drop(r.upload_pool.begin(context.device()).unwrap());
}
