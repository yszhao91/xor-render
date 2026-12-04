//! 借真实Importer作者plane，源灯按depth分组产生非空word稀疏性；两primitive自然走Count。
use super::*;
pub(super) fn data(
    payload: &xor_asset::TexturePayload,
    count: usize,
    coat: bool,
) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, mut assets) = super::super::normal_moments::fixture::data(payload);
    let first = &mut assets.meshes[0].submeshes[0];
    first.index_count = 3;
    let mut second = first.clone();
    second.index_start = 3;
    assets.meshes[0].submeshes.push(second);
    scene.objects[0].material.use_inline = true;
    scene.objects[0].material.inline_surface.metallic = 0.1;
    scene.objects[0].material.inline_surface.roughness = 0.4;
    scene.camera.as_mut().unwrap().projection = CanvasProjection::Perspective {
        vertical_fov_degrees: 60.,
        near: 0.1,
        far: 100000.,
    };
    scene.lights = super::super::local_lighting_depth::support::fixture(count, false)
        .0
        .lights;
    let tail = scene.lights.pop();
    scene
        .lights
        .sort_by(|a, b| a.position[2].total_cmp(&b.position[2]));
    scene.lights.extend(tail); // 原最后一行仍实际照亮表面，词边界不能仅凭目录计数验证。
    if coat {
        let mut normal = assets.textures[0].clone();
        normal.key = "e76-independent-coat-normal".into();
        normal.revision = 2;
        assets
            .normal_statistics
            .push(crate::production::RenderNormalMomentAsset {
                texture_key: normal.key.clone(),
                texture_revision: 2,
                chain: payload.normal_statistics.as_ref().unwrap().clone(),
            });
        assets.textures.push(normal);
        scene.objects[0].material.inline_surface.clearcoat = Some(xor_asset::ClearcoatParameters {
            factor: 0.8,
            roughness: 0.3,
            normal_scale: -1.2,
        });
        scene.objects[0].material.inline_textures.clearcoat =
            Some(xor_asset::MaterialClearcoatTextures {
                normal: Some("e76-independent-coat-normal".into()),
                ..Default::default()
            });
    }
    (scene, assets)
}
pub(super) fn requests(scene: &CanvasSceneSnapshot) -> Vec<RenderCanvasRequest> {
    vec![RenderCanvasRequest {
        auxiliary_outputs: CanvasAuxiliaryOutputs {
            normal_roughness: true,
            ..Default::default()
        },
        view_camera: Some(RenderViewCamera {
            camera: scene.camera.unwrap(),
            cut_revision: 1,
            visibility_distance: Default::default(),
        }),
        id: "e76-real-light-view".into(),
        rect: PhysicalCanvasRect::new(0, 0, 64, 64),
        profile: RenderCanvasProfile::Game,
        clear_color: [0., 0., 0., 1.],
    }]
}
pub(super) fn renderer(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    quality: SpecularAaMode,
    route: u32,
    samples: SceneMsaaMode,
    limit: u64,
) -> WgpuCanvasRenderer {
    let config = ProductionRendererConfig {
        gpu_local_light_depth: true,
        gpu_local_light_directory: true,
        gpu_local_lights: true,
        local_lighting_budget_bytes: limit,
        specular_aa: quality,
        scene_msaa: samples,
        gpu_visibility: route > 0,
        gpu_spatial_visibility: route == 2,
        gpu_mesh_lod: route == 3,
        gpu_multi_draw: route > 0,
        gpu_environment_ibl: scene.environment.mode == EnvironmentMode::HdrIbl,
        shadow_quality: ShadowQuality::Disabled,
        default_directional_light_when_empty: false,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut renderer = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    renderer
}
pub(super) fn baseline_limit(count: usize, views: usize) -> u64 {
    let table = (count as u64 * 64).max(64).next_power_of_two();
    64 + table + views as u64 * ((4 + 32) * count.div_ceil(32) as u64 * 4 + 160)
}
