//! 只合并游标之后的有界记录，不遍历完整场景。
use super::{CanvasInstanceUpdate, CanvasSceneLogChanges, SceneRecord};
use std::collections::HashMap;

pub(super) fn changes<'a>(records: impl Iterator<Item = &'a SceneRecord>) -> CanvasSceneLogChanges {
    let mut environment = None;
    let mut updates: HashMap<&str, CanvasInstanceUpdate> = HashMap::new();
    for record in records {
        let update = match record {
            SceneRecord::Instance(update) => update,
            SceneRecord::Environment(update) => {
                environment = Some(update);
                continue;
            }
        };
        let next = updates
            .entry(&update.object_id)
            .or_insert_with(|| CanvasInstanceUpdate {
                object_id: update.object_id.clone(),
                ..Default::default()
            });
        if update.position.is_some() {
            next.position = update.position;
        }
        if update.layers.is_some() {
            next.layers = update.layers;
        }
        if update.lighting_layers.is_some() {
            next.lighting_layers = update.lighting_layers;
        }
        if update.shadow_caster_policy.is_some() {
            next.shadow_caster_policy = update.shadow_caster_policy;
        }
        if update.rotation_degrees.is_some() {
            next.rotation_degrees = update.rotation_degrees;
        }
        if update.scale.is_some() {
            next.scale = update.scale;
        }
        if update.selected.is_some() {
            next.selected = update.selected;
        }
        if update.hovered.is_some() {
            next.hovered = update.hovered;
        }
        if update.material_surface.is_some() {
            next.material_surface.clone_from(&update.material_surface);
        }
    }
    let mut updates = updates.into_values().collect::<Vec<_>>();
    updates.sort_unstable_by(|a, b| a.object_id.cmp(&b.object_id));
    if let Some(last) = environment {
        CanvasSceneLogChanges::Incremental {
            instances: updates,
            environment: Some(Box::new(last.clone())),
        }
    } else {
        CanvasSceneLogChanges::Instances(updates)
    }
}
