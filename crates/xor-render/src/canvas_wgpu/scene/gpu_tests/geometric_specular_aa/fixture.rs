//! 平面位置与独立作者法线梯度；不以AA自身输出构造参照。
use super::*;

pub(super) fn scene_assets(flat: bool, phase: f32) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let vertices = [[-1., -1., 0.], [1., -1., 0.], [1., 1., 0.], [-1., 1., 0.]].map(|position| {
        RenderMeshVertex {
            position,
            normal: if flat {
                [0., 0., 1.]
            } else {
                [position[0] * 0.6, position[1] * 0.6, 0.28_f32.sqrt()]
            },
            uv: [0.5 * (position[0] + 1.), 0.5 * (1. - position[1])],
            tangent: [1., 0., 0., 1.],
        }
    });
    let assets = RenderAssetSnapshot {
        meshes: vec![RenderMeshAsset {
            animation: None,
            key: "geometric-gradient".into(),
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
    let mut object = CanvasSceneObject::new("author-gradient", CanvasSceneShape::Plane);
    object.mesh_asset = Some("geometric-gradient".into());
    object.cast_shadows = false;
    object.position = [
        phase * 2.4 / EXTENT[0] as f32,
        phase * 2.4 / EXTENT[1] as f32,
        0.,
    ];
    object.material.inline_surface.base_color = [1.; 4];
    object.material.inline_surface.metallic = 1.;
    object.material.inline_surface.roughness = 0.04;
    let mut light = CanvasSceneLight::new("specular-sun", CanvasLightKind::Directional);
    light.direction = [0., 0., -1.];
    light.intensity = 10_000.;
    let mut scene = CanvasSceneSnapshot {
        objects: vec![object],
        lights: vec![light],
        camera: Some(camera()),
        ..Default::default()
    };
    scene.environment.mode = EnvironmentMode::Disabled;
    (scene, assets)
}
fn camera() -> CanvasSceneCamera {
    CanvasSceneCamera {
        position: [0., 0., 3.],
        target: Some([0.; 3]),
        up: Some([0., 1., 0.]),
        rotation_degrees: [0.; 3],
        cull_mask: CanvasLayerMask::ALL,
        projection: CanvasProjection::Orthographic {
            vertical_size: 2.4,
            near: 0.1,
            far: 10.,
        },
    }
}
pub(super) fn request(extent: [u32; 2], profile: RenderCanvasProfile) -> RenderCanvasRequest {
    RenderCanvasRequest {
        id: "geometric-quality".into(),
        profile,
        rect: PhysicalCanvasRect::new(0, 0, extent[0], extent[1]),
        clear_color: [0., 0., 0., 1.],
        auxiliary_outputs: CanvasAuxiliaryOutputs {
            normal_roughness: true,
            ..Default::default()
        },
        view_camera: Some(RenderViewCamera {
            camera: camera(),
            cut_revision: 1,
            visibility_distance: Default::default(),
        }),
    }
}
pub(super) fn renderer(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    mode: SpecularAaMode,
    samples: SceneMsaaMode,
) -> WgpuCanvasRenderer {
    let config = ProductionRendererConfig {
        specular_aa: mode,
        specular_aa_settings: SpecularAaSettings {
            screen_space_variance: 0.15,
            threshold: 0.2,
        },
        scene_msaa: samples,
        gpu_visibility: false,
        gpu_local_lights: false,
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
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    renderer
}
