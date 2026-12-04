//! 常量作者图和正交平面；原设备/材质/帧入口出图，CPU只持作者数值。
use super::*;
#[derive(Clone, Copy, Debug)]
pub(super) struct Case {
    pub factor: f32,
    pub roughness: f32,
    pub normal_scale: f32,
    pub base_normal: Option<[u8; 4]>,
    pub coat_normal: Option<[u8; 4]>,
    pub data: bool,
    pub light: [f32; 3],
}
impl Default for Case {
    fn default() -> Self {
        Self {
            factor: 1.,
            roughness: 0.3,
            normal_scale: 1.,
            base_normal: None,
            coat_normal: None,
            data: false,
            light: [0., 0., 1.],
        }
    }
}
fn texture(key: &str, pixel: [u8; 4]) -> RenderTextureAsset {
    RenderTextureAsset {
        key: key.into(),
        revision: 1,
        srgb: false,
        cooked_bc7: None,
        mip_provenance: None,
        mips: vec![RenderTextureMip {
            width: 1,
            height: 1,
            rgba8: Arc::from(pixel),
        }],
    }
}
pub(super) fn scene(case: Case) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let mesh = RenderMeshAsset {
        animation: None,
        key: "e75-reference-plane".into(),
        revision: 1,
        uv1: None,
        vertices: [[-1., -1., 0.], [1., -1., 0.], [1., 1., 0.], [-1., 1., 0.]]
            .map(|position| RenderMeshVertex {
                position,
                normal: [0., 0., 1.],
                tangent: [1., 0., 0., 1.],
                uv: [(position[0] + 1.) / 2., (1. - position[1]) / 2.],
            })
            .into(),
        indices: Arc::from([0, 1, 2, 0, 2, 3]),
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
    };
    let mut assets = RenderAssetSnapshot {
        meshes: vec![mesh],
        ..Default::default()
    };
    let mut object = CanvasSceneObject::new("e75-reference", CanvasSceneShape::Plane);
    object.mesh_asset = Some("e75-reference-plane".into());
    object.cast_shadows = false;
    object.material.use_inline = true;
    let surface = &mut object.material.inline_surface;
    surface.base_color = [0.25, 0.5, 0.75, 1.];
    surface.metallic = 0.35;
    surface.roughness = 0.55;
    surface.emissive_color = [0.125, 0.25, 0.5];
    surface.emissive_strength = 1.;
    surface.clearcoat = Some(ClearcoatParameters {
        factor: case.factor,
        roughness: case.roughness,
        normal_scale: case.normal_scale,
    });
    let textures = &mut object.material.inline_textures;
    if let Some(pixel) = case.base_normal {
        textures.normal = Some("base-normal".into());
        assets.textures.push(texture("base-normal", pixel));
    }
    let mut coat = MaterialClearcoatTextures::default();
    if let Some(pixel) = case.coat_normal {
        coat.normal = Some("coat-normal".into());
        assets.textures.push(texture("coat-normal", pixel));
    }
    if case.data {
        coat.factor = Some("linear-data".into());
        coat.roughness = Some("linear-data".into());
        assets
            .textures
            .push(texture("linear-data", [64, 193, 33, 255]));
    }
    if case.data || case.coat_normal.is_some() {
        textures.clearcoat = Some(coat);
    }
    let mut light = CanvasSceneLight::new("e75-reference-sun", CanvasLightKind::Directional);
    light.direction = case.light.map(|v| -v);
    light.color = [1., 0.5, 0.25];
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
pub(super) fn request() -> RenderCanvasRequest {
    RenderCanvasRequest {
        id: "e75-layer-reference".into(),
        profile: RenderCanvasProfile::Game,
        rect: PhysicalCanvasRect::new(0, 0, EXTENT[0], EXTENT[1]),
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
) -> WgpuCanvasRenderer {
    let config = ProductionRendererConfig {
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
    };
    let mut renderer = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    renderer
}
