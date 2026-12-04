//! 单一有光平面，保作者Mikk/独立UV1变换与真实Storage/Attributes调用。
use super::*;
pub(in crate::canvas_wgpu::scene::gpu_tests) fn data(
    payload: &xor_asset::TexturePayload,
) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let vertices = [[-1., -1., 0.], [1., -1., 0.], [1., 1., 0.], [-1., 1., 0.]].map(|position| {
        RenderMeshVertex {
            position,
            normal: [0., 0., 1.],
            uv: [0.5 * (position[0] + 1.), 0.5 * (1. - position[1])],
            tangent: [1., 0., 0., 1.],
        }
    });
    let texture = producer::texture(payload);
    let statistics = RenderNormalMomentAsset {
        texture_key: texture.key.clone(),
        texture_revision: texture.revision,
        chain: payload.normal_statistics.as_ref().unwrap().clone(),
    };
    let assets = RenderAssetSnapshot {
        meshes: vec![RenderMeshAsset {
            animation: None,
            key: "statistical-plane".into(),
            revision: 1,
            uv1: Some(vertices.iter().map(|v| v.uv).collect::<Vec<_>>().into()),
            vertices: vertices.to_vec().into(),
            indices: vec![0, 1, 2, 0, 2, 3].into(),
            submeshes: vec![RenderSubmesh {
                primitive: Default::default(),
                volume_transform: None,
                uv1_available: true,
                tangent_tex_coord: 0,
                edge_indices: None,
                index_start: 0,
                index_count: 6,
                material_slot: 0,
                default_material: None,
            }],
        }],
        textures: vec![texture],
        normal_statistics: vec![statistics],
        ..Default::default()
    };
    let mut object = CanvasSceneObject::new("author-statistical-plane", CanvasSceneShape::Plane);
    object.mesh_asset = Some("statistical-plane".into());
    object.cast_shadows = false;
    object.material.inline_textures.normal = Some("normal-statistics-source".into());
    object.material.inline_surface.metallic = 1.;
    object.material.inline_surface.roughness = 0.04;
    let mut light = CanvasSceneLight::new("normal-variance-sun", CanvasLightKind::Directional);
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
pub(in crate::canvas_wgpu::scene::gpu_tests) fn request(
    extent: [u32; 2],
    profile: RenderCanvasProfile,
) -> RenderCanvasRequest {
    RenderCanvasRequest {
        id: "normal-statistical-view".into(),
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
pub(in crate::canvas_wgpu::scene::gpu_tests) fn renderer(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    mode: SpecularAaMode,
    samples: SceneMsaaMode,
    visible: bool,
) -> WgpuCanvasRenderer {
    let config = ProductionRendererConfig {
        specular_aa: mode,
        specular_aa_settings: SpecularAaSettings {
            screen_space_variance: 0.15,
            threshold: 0.2,
        },
        scene_msaa: samples,
        gpu_visibility: visible,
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
