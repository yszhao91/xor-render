//! Delta全批业务预检；返回拥有的提交数据，不接触渲染器/GPU/脏集合。
use super::super::transforms::{instance_transform, matrix_is_finite, moved_pick_path};
use crate::canvas_scene::{
    CanvasDeltaError, CanvasInstanceDelta, CanvasLayerMask, CanvasSceneSnapshot,
    CanvasShadowCasterPolicy,
};
use crate::production::RenderMaterialSurface;
use std::collections::{HashMap, HashSet};

pub(super) struct ResolvedUpdate {
    pub(super) index: usize,
    pub(super) position: [f32; 3],
    pub(super) rotation: [f32; 3],
    pub(super) scale: [f32; 3],
    pub(super) selected: bool,
    pub(super) hovered: bool,
    pub(super) layers: CanvasLayerMask,
    pub(super) lighting_layers: CanvasLayerMask,
    pub(super) shadow_caster_policy: CanvasShadowCasterPolicy,
    pub(super) material_surface: Option<RenderMaterialSurface>,
    pub(super) transform_changed: bool,
    pub(super) pick_path: Option<Vec<[f32; 3]>>,
}

pub(super) fn plan(
    scene: &CanvasSceneSnapshot,
    indices: &HashMap<String, usize>,
    revision: u64,
    delta: &CanvasInstanceDelta,
    scene_dirty: bool,
) -> Result<Vec<ResolvedUpdate>, CanvasDeltaError> {
    if delta.base_revision != revision {
        return Err(CanvasDeltaError::RevisionConflict {
            expected: delta.base_revision,
            actual: revision,
        });
    }
    if delta.base_revision.checked_add(1) != Some(delta.revision) {
        return Err(CanvasDeltaError::NonSequentialRevision);
    }
    if indices.len() != scene.objects.len() {
        return Err(CanvasDeltaError::InvalidObject {
            object_id: String::new(),
            reason: "权威快照包含重复对象 ID，必须先修复",
        });
    }
    let mut seen = HashSet::with_capacity(delta.updates.len());
    let mut resolved = Vec::with_capacity(delta.updates.len());
    for update in &delta.updates {
        let invalid = |reason| CanvasDeltaError::InvalidObject {
            object_id: update.object_id.clone(),
            reason,
        };
        if update.object_id.is_empty() || !seen.insert(update.object_id.as_str()) {
            return Err(invalid("对象 ID 为空或重复"));
        }
        let index = *indices
            .get(&update.object_id)
            .ok_or_else(|| invalid("对象不存在"))?;
        let object = scene
            .objects
            .get(index)
            .filter(|o| o.id == update.object_id)
            .ok_or_else(|| invalid("对象来源索引与身份不一致"))?;
        let position = update.position.unwrap_or(object.position);
        let rotation = update.rotation_degrees.unwrap_or(object.rotation_degrees);
        let scale = update.scale.unwrap_or(object.scale);
        if let Some(surface) = &update.material_surface {
            if !surface.is_finite()
                || surface
                    .validate_clearcoat(&object.material.inline_textures)
                    .and_then(|_| surface.validate_specular(&object.material.inline_textures))
                    .is_err()
            {
                return Err(invalid("材质参数必须是有限数值"));
            }
        }
        let transform_changed = position != object.position
            || rotation != object.rotation_degrees
            || scale != object.scale;
        let shadow_caster_policy = update
            .shadow_caster_policy
            .unwrap_or(object.shadow_caster_policy);
        let geometry_required = shadow_caster_policy.keeps_geometry(
            object.visible,
            object.renderable,
            object.cast_shadows,
        );
        if position
            .iter()
            .chain(&rotation)
            .chain(&scale)
            .any(|v| !v.is_finite())
        {
            return Err(invalid("变换分量必须有限"));
        }
        if geometry_required
            && (transform_changed || scene_dirty || !object.keeps_render_geometry())
        {
            let matrix = instance_transform(position, rotation, scale);
            if scale.contains(&0.0)
                || !matrix_is_finite(matrix)
                || !matrix_is_finite(matrix.inverse())
            {
                return Err(invalid("渲染对象变换必须有限且可逆"));
            }
        }
        resolved.push(ResolvedUpdate {
            index,
            position,
            rotation,
            scale,
            selected: update.selected.unwrap_or(object.selected),
            hovered: update.hovered.unwrap_or(object.hovered),
            layers: update.layers.unwrap_or(object.layers),
            lighting_layers: update.lighting_layers.unwrap_or(object.lighting_layers),
            shadow_caster_policy,
            material_surface: update.material_surface.clone(),
            transform_changed,
            pick_path: if transform_changed && !object.pick_path.is_empty() {
                Some(moved_pick_path(object, position, rotation, scale).map_err(invalid)?)
            } else {
                None
            },
        });
    }
    Ok(resolved)
}

#[cfg(test)]
mod tests;
