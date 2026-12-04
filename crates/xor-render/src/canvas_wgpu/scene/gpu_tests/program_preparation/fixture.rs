//! 复用已验真作者输入；当前需求均通过正常renderer编码，不直接调用私有工厂。
use super::*;
use crate::canvas_scene::{CanvasLayerMask, CanvasSceneLight};
use crate::production::RenderAlphaMode;

pub(super) fn input() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, mut assets) = f::scene();
    let lod_assets = super::super::lod::fixture::assets();
    assets.meshes.extend(lod_assets.meshes);
    assets.mesh_lods.extend(lod_assets.mesh_lods);
    for (index, mut object) in super::super::lod::fixture::scene()
        .objects
        .into_iter()
        .enumerate()
    {
        object.id = format!("program-lod-{index}");
        object.position = [
            if index == 0 { -1.5 } else { 1.5 },
            1.5,
            if index == 0 { 15.0 } else { -12.0 },
        ];
        object.layers = CanvasLayerMask::from_bits(3);
        scene.objects.push(object);
    }
    let mut mirrored = scene.objects[0].clone();
    mirrored.id = "program-mirrored-mask".into();
    mirrored.position[0] = -1.0;
    mirrored.scale[0] = -mirrored.scale[0];
    mirrored.material.inline_surface.double_sided = false;
    scene.objects.push(mirrored);
    let mut blend = CanvasSceneObject::new("program-transparent", CanvasSceneShape::Cube);
    blend.position = [0.0, 1.0, 10.0];
    blend.layers = CanvasLayerMask::from_bits(3);
    blend.scale = [0.6; 3];
    blend.material.inline_surface.alpha_mode = RenderAlphaMode::Blend;
    blend.material.inline_surface.base_color = [0.3, 0.6, 0.8, 0.4];
    scene.objects.push(blend);
    (scene, assets)
}

pub(super) fn opaque(source: &CanvasSceneSnapshot) -> CanvasSceneSnapshot {
    let mut result = source.clone();
    // CSM启用时即使cast=false的非空mesh仍会准备caster；真正空基线才不提前发布。
    result.objects.clear();
    result
}

pub(super) fn config(mode: DirectionalShadowMode) -> ProductionRendererConfig {
    let mut config = f::config(mode, true);
    // 原生产合同明确LOD/M1互斥；两个合法scene一起覆盖有限程序family。
    config.gpu_mesh_lod = mode == DirectionalShadowMode::Cascades2;
    config.gpu_occlusion_producer = mode == DirectionalShadowMode::Cascades4;
    config.geometry_page_bytes = 8192;
    config
}

pub(super) fn renderer(
    ctx: &Arc<GpuContext>,
    source: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
    fixed_count: bool,
) -> WgpuCanvasRenderer {
    let mut renderer = f::renderer(ctx, source, assets, config);
    // 本新合同按真实native上限，不复用旧E59人为cap3，也不更改它。
    renderer.scene.draw_count_limit = if fixed_count {
        None
    } else {
        ctx.indexed_indirect_count_support().max_count()
    };
    renderer
}

pub(super) fn no_render(renderer: &mut WgpuCanvasRenderer, ctx: &Arc<GpuContext>) {
    super::super::scene_msaa::fixture::encode(renderer, ctx, f::EXTENT, &[], 1, true, false)
        .unwrap()
        .submit(ctx);
}

pub(super) fn settle(renderer: &mut WgpuCanvasRenderer, ctx: &Arc<GpuContext>) {
    drop(renderer.upload_pool.begin(ctx.device()).unwrap());
    assert_eq!(renderer.upload_pool.test_pending_transfer_count(), 0);
}

pub(super) fn cow(source: &CanvasSceneSnapshot) -> CanvasSceneSnapshot {
    let mut result = source.clone();
    let mut object = source.objects[1].clone();
    object.id = "program-cow-new-source".into();
    object.position[0] += 0.5;
    result.objects.push(object);
    result
}

pub(super) fn light(source: &CanvasSceneSnapshot) -> &CanvasSceneLight {
    &source.lights[0]
}
