//! 混合真实原件：四patch地形、隐藏Mask、不同几何风动与八影响动画共用阴影。
use super::*;
use crate::canvas_scene::{CanvasTerrainBinding, CanvasWindParameters};

pub(super) fn input() -> (
    CanvasSceneSnapshot,
    RenderAssetSnapshot,
    RenderAssetSnapshot,
) {
    let (mut scene, mut assets) = f::data();
    let mut sun = CanvasSceneLight::new("multi-shadow-sun", CanvasLightKind::Directional);
    sun.direction = [-0.3, -0.5, -1.0];
    sun.intensity = 1500.;
    scene.lights.push(sun);
    for (index, shape) in [CanvasSceneShape::Sphere, CanvasSceneShape::Plane]
        .into_iter()
        .enumerate()
    {
        let mut object = CanvasSceneObject::new(format!("wind-geometry-{index}"), shape);
        object.position = [-0.7, 0.25, 1.5 + index as f32];
        object.scale = [0.4; 3];
        object.material.inline_surface.double_sided = true;
        object.wind = Some(CanvasWindParameters {
            enabled: true,
            frequency_hz: 0.,
            phase_radians: std::f32::consts::FRAC_PI_2,
            root_height: -1.,
            amplitude: 0.125,
            ..Default::default()
        });
        scene.objects.push(object);
    }
    // 复用已验收的八影响资产原件；动态base不能被并入静态绑定范围。
    let (mut skin_scene, skin_assets) = super::super::super::skinning::fixture::scene(false);
    for object in &mut skin_scene.objects {
        object.cast_shadows = true;
        object.material.inline_surface.unlit = false;
        object.position[2] += 1.5;
        object.scale = [0.4; 3];
    }
    scene.objects.extend(skin_scene.objects);
    assets.meshes.extend(skin_assets.meshes.iter().cloned());
    terrain(&mut scene, &mut assets);
    (scene, assets, skin_assets)
}

fn terrain(scene: &mut CanvasSceneSnapshot, assets: &mut RenderAssetSnapshot) {
    let mut heights = vec![0.; 17 * 17];
    heights[4 * 17 + 4] = 0.5;
    let source = Arc::new(
        xor_asset::HeightfieldPayload::from_heights(17, 17, heights.into(), Default::default())
            .unwrap(),
    );
    let settings = TerrainGridSettings {
        chunk_cells: 8,
        pixel_error: 0.5,
    };
    let (mesh, pair) = RenderTerrainGridAsset::from_heightfield(
        "terrain:multi-shadow-terrain".into(),
        1,
        source,
        [4., 1., 4.],
        settings,
        16 << 20,
    )
    .unwrap();
    let mut actor = CanvasSceneObject::new("multi-shadow-terrain", CanvasSceneShape::Plane);
    actor.mesh_asset = Some(mesh.key.clone());
    actor.position = [0., -1., 1.];
    actor.material.use_inline = true;
    actor.material.inline_surface.double_sided = true;
    scene.terrain_bindings.push(CanvasTerrainBinding {
        object_id: actor.id.clone(),
        heightfield: None,
        control_map: None,
        size: pair.size(),
        resolution: [17, 17],
        settings,
    });
    scene.objects.push(actor);
    assets.meshes.push(mesh);
    assets.terrain_grids.push(pair);
}

pub(super) fn renderer(
    ctx: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    multi: bool,
    lod: bool,
) -> WgpuCanvasRenderer {
    let config = ProductionRendererConfig {
        gpu_visibility: true,
        gpu_spatial_visibility: false,
        gpu_mesh_lod: lod,
        gpu_multi_draw: multi,
        gpu_local_lights: false,
        gpu_environment_ibl: false,
        target_budget_bytes: 128 << 20,
        shadow_quality: ShadowQuality::Low,
        directional_shadow_mode: DirectionalShadowMode::Cascades4,
        default_directional_light_when_empty: false,
        bloom: BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    };
    super::super::super::data_layers::fixture::renderer(ctx, scene, assets, config)
}
