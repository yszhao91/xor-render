//! 冷光源/视口政策目录：按优先级和原灯序稳定调度；不重排直接照明灯表。
use super::types::*;
use crate::{
    canvas_scene::{CanvasLightKind, CanvasSceneSnapshot},
    canvas_wgpu::{CanvasRenderError, views::FrameViewsPlan},
};
#[cfg(test)]
pub(super) fn prepare(
    source: &CanvasSceneSnapshot,
    views: &FrameViewsPlan,
) -> Result<LocalShadowGeometry, CanvasRenderError> {
    prepare_with_limit(source, views, 4096)
}
pub(super) fn prepare_with_limit(
    source: &CanvasSceneSnapshot,
    views: &FrameViewsPlan,
    limit: u32,
) -> Result<LocalShadowGeometry, CanvasRenderError> {
    let mut result = LocalShadowGeometry::default();
    let mut masks = Vec::new();
    for view in views.views() {
        result.view_masks[view.output_slot as usize] = Some(view.cull_mask);
        if !masks.contains(&view.cull_mask) {
            masks.push(view.cull_mask);
        }
    }
    let mut requests = Vec::new();
    let mut light_index = 0u32;
    for (source_index, light) in source.lights.iter().enumerate() {
        if !light.enabled {
            continue;
        }
        crate::canvas_scene::light_validation::validate_light_fields(light)
            .map_err(|reason| CanvasRenderError::InvalidSceneLight { reason })?;
        if light.intensity <= 0.0 || light.kind == CanvasLightKind::Directional {
            continue;
        }
        if light.local_shadow.enabled && light_index < limit {
            for (mask_order, &mask) in masks.iter().enumerate() {
                requests.push((
                    light.local_shadow.priority,
                    light_index,
                    source_index,
                    mask_order,
                    mask,
                ));
            }
        }
        light_index += 1;
    }
    result.diagnostics.requested_families = requests.len() as u32;
    requests.sort_by_key(|&(priority, index, _, mask_order, _)| {
        (std::cmp::Reverse(priority), index, mask_order)
    });
    for &(_, index, source_index, _, mask) in requests.iter().take(MAX_FAMILIES) {
        let light = &source.lights[source_index];
        let matrices = super::projection::matrices(light);
        if matrices.iter().flatten().flatten().any(|x| !x.is_finite()) {
            return Err(CanvasRenderError::InvalidSceneLight {
                reason: "局部阴影投影超出有限数值范围",
            });
        }
        let first_face = result.faces.len() as u32;
        let family = result.families.len() as u32;
        result.families.push(LocalShadowFamily {
            light_index: index,
            camera_mask: mask,
            caster_mask: light.shadow_caster_mask.bits(),
            position: light.position,
            first_face,
            face_count: matrices.len() as u32,
        });
        result
            .faces
            .extend(matrices.into_iter().map(|matrix| LocalShadowRasterParams {
                matrix,
                masks: [mask, light.shadow_caster_mask.bits(), 0, 0],
            }));
        result.resolution = result.resolution.max(light.local_shadow.resolution);
        for (slot, current) in result.view_masks.iter().enumerate() {
            if *current == Some(mask) {
                result.view_families[slot].push(family);
            }
        }
    }
    result.diagnostics.selected_families = result.families.len() as u32;
    result.diagnostics.unselected_families =
        result.diagnostics.requested_families - result.diagnostics.selected_families;
    result.diagnostics.selected_faces = result.faces.len() as u32;
    result.diagnostics.actual_resolution = result.resolution;
    Ok(result)
}
