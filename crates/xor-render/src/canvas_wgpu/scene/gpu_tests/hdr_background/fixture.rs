//! 正式renderer只移除物体以观察背景，不换内部目标/PSO或伪造源Cube。
use super::super::scene_msaa::fixture::{Capture, Pending};
use super::*;
use crate::canvas::RenderViewCamera;
use xor_asset::importers::environment::{EnvironmentMetadata, EnvironmentPayload};

pub(super) const EXTENT: [u32; 2] = [48, 32];

pub(super) fn assets(revision: u64) -> RenderAssetSnapshot {
    let width = 64;
    let pixels = (0..32)
        .flat_map(|y| {
            (0..width).map(move |x| {
                // 作者方向色直接由球坐标定义，不用生产Cube/矩阵工具构造输入。
                let longitude = ((f64::from(x) + 0.5) / 64.0 - 0.5) * std::f64::consts::TAU;
                let latitude = (0.5 - (f64::from(y) + 0.5) / 32.0) * std::f64::consts::PI;
                let n = [
                    latitude.cos() * longitude.cos(),
                    latitude.sin(),
                    latitude.cos() * longitude.sin(),
                ];
                [
                    (0.5 + 0.25 * n[0]) as f32,
                    (0.5 + 0.25 * n[1]) as f32,
                    (0.5 + 0.25 * n[2]) as f32,
                    1.0,
                ]
            })
        })
        .collect::<Vec<_>>();
    let payload =
        EnvironmentPayload::from_rgba32f(width, 32, pixels.into(), EnvironmentMetadata::default())
            .unwrap();
    RenderAssetSnapshot {
        environments: vec![RenderEnvironmentAsset::from_payload(
            "e63-direction",
            "方向色",
            revision,
            payload,
        )
        .unwrap()],
        ..Default::default()
    }
}

pub(super) fn scene(assets: &RenderAssetSnapshot) -> CanvasSceneSnapshot {
    let mut scene = CanvasSceneSnapshot::default();
    scene.environment.mode = EnvironmentMode::HdrIbl;
    scene.environment.asset_key = Some(assets.environments[0].asset_key().clone());
    scene
}

pub(super) fn camera(forward: [f32; 3], orthographic: bool) -> CanvasSceneCamera {
    CanvasSceneCamera {
        position: [0.0; 3],
        target: Some(forward),
        up: Some([0.0, 1.0, 0.0]),
        rotation_degrees: [0.0; 3],
        cull_mask: CanvasLayerMask::ALL,
        projection: if orthographic {
            CanvasProjection::Orthographic {
                vertical_size: 6.0,
                near: 0.1,
                far: 100.0,
            }
        } else {
            CanvasProjection::Perspective {
                vertical_fov_degrees: 60.0,
                near: 0.1,
                far: 100.0,
            }
        },
    }
}

pub(super) fn views() -> Vec<RenderCanvasRequest> {
    [
        (RenderCanvasProfile::Scene3D, [0.0, 0.0, -1.0], false),
        (RenderCanvasProfile::Game, [1.0, 0.0, 0.0], true),
        (RenderCanvasProfile::Cad, [0.0, 0.0, -1.0], false),
    ]
    .into_iter()
    .enumerate()
    .map(
        |(index, (profile, forward, orthographic))| RenderCanvasRequest {
            auxiliary_outputs: Default::default(),
            id: format!("e63-sky-{index}"),
            rect: PhysicalCanvasRect::new(index as u32 * 16, 0, 16, 32),
            profile,
            clear_color: [0.125, 0.25, 0.5, 1.0],
            view_camera: Some(RenderViewCamera {
                visibility_distance: Default::default(),
                camera: camera(forward, orthographic),
                cut_revision: 1,
            }),
        },
    )
    .collect()
}

pub(super) fn renderer(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) -> WgpuCanvasRenderer {
    let config = ProductionRendererConfig {
        gpu_visibility: false,
        gpu_mesh_lod: false,
        gpu_multi_draw: false,
        gpu_local_lights: false,
        gpu_environment_ibl: true,
        default_directional_light_when_empty: false,
        shadow_quality: ShadowQuality::Disabled,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut renderer = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    renderer
}

pub(super) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
) -> Pending {
    super::super::scene_msaa::fixture::encode(renderer, context, EXTENT, requests, 1, true, true)
        .unwrap()
}
pub(super) fn draw(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
    label: &str,
) -> Capture {
    let capture = encode(renderer, context, requests).submit(context);
    save(label, &capture);
    super::super::image::save(
        label,
        "json",
        &serde_json::to_vec_pretty(&renderer.diagnostics()).unwrap(),
    );
    capture
}
pub(super) fn save(label: &str, capture: &Capture) {
    super::super::image::save(label, "rgba", &capture.output);
    super::super::image::save(label, "rgba16f", &capture.hdr);
}
