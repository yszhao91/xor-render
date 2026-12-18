//! 变化来源收集；规范owner元数据与位姿/重排原因分离。
use super::super::gpu_scene::{ObjectKey, ObjectMetaWrite};
use super::*;
impl PersistentInstances {
    pub(super) fn collect_changes<'a, const RESERVE_DELTA: bool>(
        &self,
        objects: impl Iterator<Item = (usize, Option<&'a CanvasSceneObject>)>,
        gizmo_mode: CanvasGizmoMode,
        numeric_material: bool,
        remap_sources: bool,
        planning_mesh: Option<PlanningMesh<'_>>,
    ) -> Option<InstanceChanges> {
        let mesh = planning_mesh.map(|source| source.mesh);
        // Delta只按k预留；完整快照不能为N个稳定对象提前分配脏记录。
        let changed_capacity = if RESERVE_DELTA && !remap_sources {
            objects.size_hint().0
        } else {
            0
        };
        let mut changes = InstanceChanges {
            source_records: remap_sources.then(|| Vec::with_capacity(self.source_records.len())),
            shadow_caster_opt_in_count: self.shadow_caster_opt_in_count(),
            states: Vec::new(),
            writes: Vec::new(),
            surfaces: Vec::new(),
            materials: Vec::new(),
            transforms: Vec::new(),
            metadata: Vec::new(),
            has_pose_changes: false,
            has_shading_changes: false,
            sources_remapped: false,
        };
        for (source, object) in objects {
            let object = object?;
            let index = if remap_sources {
                *self.identities.get(object.id.as_str())?
            } else {
                *self.source_records.get(source)?
            };
            let record = self.records.get(index)?;
            // 旧来源映射不能把重排后的其他对象误作本记录，失配仍返回完整装配。
            if record.id.as_ref() != object.id.as_str() {
                return None;
            }
            if let Some(remap) = &mut changes.source_records {
                changes.sources_remapped |= self.source_records.get(source) != Some(&index);
                remap.push(index);
            }
            if !record.compatible(object, numeric_material) {
                return None;
            }
            if record.material.inline_surface != object.material.inline_surface {
                changes.has_shading_changes = true;
                let parameters = super::super::materials::MaterialParameters::from_inline(
                    &object.material.inline_surface,
                    &object.material.inline_textures,
                );
                for slot in &record.inline_slots {
                    let mut current = parameters;
                    if let Some(source) = planning_mesh {
                        let previous = source.material_parameters_for_draw(*slot)?;
                        current.optics[2] = previous.optics[2];
                        // 来源变动在帧计划前强制Full；数值Delta保当前已提交参数行的派生数据。
                        current.optics[3] = previous.optics[3];
                        current.lightmap_atlas = previous.lightmap_atlas;
                    }
                    changes.materials.push((*slot, current));
                }
                changes
                    .surfaces
                    .push((index, object.material.inline_surface.clone()));
            }
            let state = InstanceState::from(object);
            if state == record.state {
                continue;
            }
            // 无预留实例的旧路径仍需完整装配。编辑场景选中和取消只改工具层。
            if object.visible
                && gizmo_mode != CanvasGizmoMode::Hidden
                && record.gizmo_slots.is_empty()
                && state.selected != record.state.selected
            {
                return None;
            }
            let pose_changed = state.position != record.state.position
                || state.rotation != record.state.rotation
                || state.scale != record.state.scale;
            changes.has_pose_changes |= pose_changed;
            changes.has_shading_changes |= state.lighting_layers != record.state.lighting_layers;
            changes.shadow_caster_opt_in_count -= usize::from(record.opt_in_counted());
            changes.shadow_caster_opt_in_count += usize::from(
                object.keeps_render_geometry() && object.shadow_caster_policy.is_opt_in(),
            );
            changes.metadata.push(ObjectMetaWrite {
                owner: ObjectKey::Object(record.id.clone()),
                interaction_flags: u32::from(state.hovered) | (u32::from(state.selected) << 1),
                layers: state.layers,
                lighting_layers: state.lighting_layers,
                shadow_flags: state.shadow_caster_policy.metadata_flags(object.visible),
            });
            if !record.slots.is_empty() {
                let instance = preparation::prepare(record, object, mesh)?;
                if RESERVE_DELTA && changes.writes.is_empty() {
                    changes.writes.reserve(changed_capacity);
                }
                if mesh.is_some() && pose_changed {
                    if RESERVE_DELTA && changes.transforms.is_empty() {
                        changes.transforms.reserve(changed_capacity);
                    }
                    changes.transforms.push((source, changes.writes.len()));
                }
                changes
                    .writes
                    .extend(record.slots.iter().map(|slot| (*slot, instance)));
            }
            if (state.selected != record.state.selected
                || state.position != record.state.position
                || state.gizmo_basis != record.state.gizmo_basis
                || state.layers != record.state.layers
                || state.lighting_layers != record.state.lighting_layers)
                && !record.gizmo_slots.is_empty()
            {
                if RESERVE_DELTA && changes.writes.is_empty() {
                    changes.writes.reserve(changed_capacity);
                }
                let layers = if state.selected { state.layers } else { 0 };
                let gizmo = if state.position == record.state.position
                    && state.gizmo_basis == record.state.gizmo_basis
                {
                    mesh.and_then(|m| m.instances.get(record.gizmo_slots[0] as usize))
                        .copied()
                } else {
                    None
                }
                .unwrap_or_else(|| {
                    SceneInstance::new(state.gizmo_basis.transform(state.position), [1.0; 4])
                })
                .with_layers(layers)
                .with_lighting_layers(state.lighting_layers)
                .with_debug_passthrough();
                changes.metadata.push(ObjectMetaWrite {
                    owner: ObjectKey::Gizmo(record.id.clone()),
                    interaction_flags: 4,
                    layers,
                    lighting_layers: state.lighting_layers,
                    shadow_flags: 0,
                });
                changes
                    .writes
                    .extend(record.gizmo_slots.iter().map(|slot| (*slot, gizmo)));
            }
            if RESERVE_DELTA && changes.states.is_empty() {
                changes.states.reserve(changed_capacity);
            }
            changes.states.push((index, state));
        }
        preparation::order_writes(&mut changes);
        changes.materials.sort_unstable_by_key(|(slot, _)| *slot);
        Some(changes)
    }
}
