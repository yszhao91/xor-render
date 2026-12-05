//! ABI2真实Host时间与逐视图输入；Main用独立内建材质，片元位置用独立像素oracle。
use super::*;
use crate::{
    canvas::{PhysicalCanvasRect, RenderCanvasProfile},
    canvas_scene::{CanvasLayerMask, CanvasProjection, CanvasSceneCamera},
    production::RenderMaterialSurface,
};
mod multiview;
mod time;

fn sources(
    source: &str,
    key: &str,
) -> (
    CanvasSceneSnapshot,
    CanvasSceneSnapshot,
    RenderAssetSnapshot,
) {
    let (mut actual, mut reference, mut assets) = fixture::sources(0.25, [1.0; 3]);
    actual.objects.truncate(1);
    reference.objects.truncate(1);
    let surface = RenderMaterialSurface {
        roughness: 0.9,
        emissive_strength: 1.0,
        ..Default::default()
    };
    assets.materials.push(support::material(
        key,
        surface.clone(),
        Default::default(),
        support::compiled(source),
    ));
    support::bind(&mut actual.objects[0], key);
    let r = &mut reference.objects[0].material;
    r.use_inline = true;
    r.slots.clear();
    r.inline_graph = None;
    r.inline_textures = Default::default();
    r.inline_surface = surface;
    (actual, reference, assets)
}
