//! 有界真实纹理/四边形夹具；读回借公共帧封套，不在CPU填造输出附件。
use super::super::*;
use crate::{
    canvas::{CanvasAuxiliaryOutputs, RenderViewCamera},
    canvas_scene::{CanvasGizmoMode, EnvironmentMode},
    production::{
        RenderAlphaMode, RenderAssetSnapshot, RenderMaterialTextures, RenderMeshVertex,
        SceneMsaaMode,
    },
};
use std::sync::Arc;
pub(super) fn source(alpha: u8) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, mut assets) = super::super::alpha_reference::fixture(false);
    scene.environment.mode = EnvironmentMode::Disabled;
    let o = &mut scene.objects[0];
    o.id = "area-probability".into();
    o.material.use_inline = true;
    o.material.inline_textures = RenderMaterialTextures {
        base_color: Some("area-source".into()),
        ..Default::default()
    };
    o.material.inline_surface = crate::production::RenderMaterialSurface {
        base_color: [1., 1., 1., 0.75],
        alpha_mode: RenderAlphaMode::Mask,
        alpha_cutoff: 0.5,
        mask_coverage: xor_asset::MaterialMaskCoverage::AreaHash,
        unlit: true,
        roughness: 0.55,
        ..Default::default()
    };
    let vertices = [[-8., -4., 0.], [8., -4., 0.], [8., 4., 0.], [-8., 4., 0.]];
    let uv = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]];
    assets.meshes[0].vertices = (0..4)
        .map(|i| RenderMeshVertex {
            position: vertices[i],
            uv: uv[i],
            normal: [0., 0., 1.],
            tangent: [1., 0., 0., 1.],
        })
        .collect::<Vec<_>>()
        .into();
    assets.meshes[0].indices = vec![0, 1, 2, 0, 2, 3].into();
    assets.meshes[0].submeshes[0].index_count = 6;
    let p = f64::from(alpha) / 255.;
    let rgba = vec![srgb(0.25 * p), srgb(0.5 * p), srgb(0.75 * p), alpha];
    assets.textures[0].key = "area-source".into();
    assets.textures[0].srgb = true;
    assets.textures[0].mips[0].width = 1;
    assets.textures[0].mips[0].height = 1;
    assets.textures[0].mips[0].rgba8 = rgba.into();
    assets.textures[0].mip_provenance = Some(
        xor_asset::TextureMipProvenance::for_recipe(xor_asset::TextureMipRecipe::Color {
            alpha: xor_asset::TextureAlphaFilter::mask_area_probability(0.5, 0.75).unwrap(),
        })
        .unwrap(),
    );
    // 独立角落亮标记让p=0仍满足原捕获器非空HDR合同；不参与中央统计或任何阴影。
    let mut anchor = CanvasSceneObject::new("anchor", CanvasSceneShape::Cube);
    anchor.position = [6.5, 3.3, 0.5];
    anchor.scale = [0.4; 3];
    anchor.cast_shadows = false;
    anchor.material.use_inline = true;
    anchor.material.inline_surface.unlit = true;
    scene.objects.push(anchor);
    (scene, assets)
}
fn srgb(x: f64) -> u8 {
    let v = if x <= 0.0031308 {
        12.92 * x
    } else {
        1.055 * x.powf(1. / 2.4) - 0.055
    };
    (v * 255.).round() as u8
}
pub(super) fn linear(byte: u8) -> f64 {
    let v = f64::from(byte) / 255.;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}
pub(super) fn renderer(
    context: &Arc<xor_gpu::GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    route: u32,
) -> WgpuCanvasRenderer {
    let config = ProductionRendererConfig {
        scene_optional_pipeline_limit: 128,
        scene_msaa: SceneMsaaMode::Disabled,
        gpu_visibility: route > 0,
        gpu_spatial_visibility: route == 2,
        gpu_multi_draw: route == 2,
        gpu_environment_ibl: false,
        gpu_local_lights: false,
        shadow_quality: ShadowQuality::Low,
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
    context: &Arc<xor_gpu::GpuContext>,
    scene: &CanvasSceneSnapshot,
    label: &str,
) -> super::super::temporal_motion::capture::Capture {
    let requests = [RenderCanvasRequest {
        id: "area-view".into(),
        rect: PhysicalCanvasRect::new(0, 0, 64, 32),
        profile: RenderCanvasProfile::Game,
        clear_color: [0., 0., 0., 1.],
        auxiliary_outputs: CanvasAuxiliaryOutputs {
            depth: true,
            normal_roughness: true,
            object_id: true,
            motion_vectors: true,
        },
        view_camera: scene.camera.map(|camera| RenderViewCamera {
            camera,
            cut_revision: 0,
            visibility_distance: Default::default(),
        }),
    }];
    super::super::temporal_motion::capture::submit(
        super::super::temporal_motion::capture::encode(r, context, &requests).unwrap(),
        context,
        label,
    )
}
pub(super) fn pixels() -> impl Iterator<Item = usize> {
    (4..28).flat_map(|y| (4..60).map(move |x| y * 64 + x))
}
