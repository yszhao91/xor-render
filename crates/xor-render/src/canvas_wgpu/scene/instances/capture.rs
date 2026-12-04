//! 冷装配建立ID索引；版本内Delta直接访问连续缓存，来源映射与状态一起提交。
use super::super::mesh::SceneMesh;
use super::*;

impl PersistentInstances {
    pub(in crate::canvas_wgpu::scene) fn invalidate(&mut self) {
        self.valid = false;
    }

    pub(in crate::canvas_wgpu::scene) fn capture(
        &mut self,
        scene: &CanvasSceneSnapshot,
        mesh: &SceneMesh,
        gizmo_mode: CanvasGizmoMode,
    ) {
        self.records.clear();
        self.identities.clear();
        self.source_records.clear();
        self.records.reserve(scene.objects.len());
        self.source_records.reserve(scene.objects.len());
        self.gizmo_mode = gizmo_mode;
        self.shadow_caster_opt_in_count = 0;
        for object in &scene.objects {
            self.shadow_caster_opt_in_count += usize::from(
                object.keeps_render_geometry() && object.shadow_caster_policy.is_opt_in(),
            );
            let id: Arc<str> = Arc::from(object.id.as_str());
            let index = self.records.len();
            self.identities.insert(id.clone(), index);
            self.source_records.push(index);
            self.records.push(InstanceRecord {
                native_inline: false,
                interaction_role: object.interaction_role,
                id,
                shape: object.shape,
                mesh_asset: object.mesh_asset.clone(),
                lightmap: object.lightmap.clone(),
                wind: object.wind,
                material: object.material.clone(),
                visible: object.visible,
                renderable: object.renderable,
                casts_shadow: object.cast_shadows,
                state: InstanceState::from(object),
                slots: Vec::new(),
                gizmo_slots: Vec::new(),
                inline_slots: Vec::new(),
                lod_eligibility_tracked: false,
            });
        }
        let mut batch_index = 0;
        for (slot, owner) in mesh.instance_objects.iter().enumerate() {
            while mesh
                .batches
                .get(batch_index)
                .is_some_and(|b| b.instances.end <= slot as u32)
            {
                batch_index += 1;
            }
            if let Some(index) = owner
                .as_ref()
                .and_then(|id| self.identities.get(id.as_str()))
            {
                let record = &mut self.records[*index];
                record.slots.push(slot as u32);
                if mesh.inline_parameters[slot] {
                    record.native_inline |= mesh.batches.get(batch_index).is_some_and(|b| {
                        b.instances.contains(&(slot as u32)) && b.primitive.is_authored_line()
                    });
                    record.inline_slots.push(slot as u32);
                    // 在已有槽遍历中记录资格依赖；不为稀疏帧增加一次全来源扫描。
                    record.lod_eligibility_tracked |=
                        mesh.lod.sources.get(slot).is_some_and(|source| {
                            source.levels[1] > 1
                                && super::lod_eligibility::object_alpha_can_lod(&record.material)
                        });
                }
            }
        }
        self.valid = true;
        for (slot, owner) in &mesh.gizmo_instances {
            self.records[self.identities[owner.as_str()]]
                .gizmo_slots
                .push(*slot);
        }
        // 冷装配只计算一次容量，禁止为了诊断在每个稀疏帧重新遍历N条缓存。
        self.cached_capacity_bytes = (self.records.capacity()
            * std::mem::size_of::<InstanceRecord>()
            + self.source_records.capacity() * std::mem::size_of::<usize>()
            + self
                .records
                .iter()
                .map(|r| {
                    (r.slots.capacity() + r.gizmo_slots.capacity() + r.inline_slots.capacity()) * 4
                        + r.id.len()
                })
                .sum::<usize>()) as u64;
    }

    pub(in crate::canvas_wgpu::scene) fn commit(&mut self, changes: InstanceChanges) {
        self.shadow_caster_opt_in_count = changes.shadow_caster_opt_in_count;
        for (index, surface) in changes.surfaces {
            self.records[index].material.inline_surface = surface;
        }
        for (index, state) in changes.states {
            self.records[index].state = state;
        }
        if let Some(source_records) = changes.source_records {
            self.cached_capacity_bytes -=
                (self.source_records.capacity() * std::mem::size_of::<usize>()) as u64;
            self.cached_capacity_bytes +=
                (source_records.capacity() * std::mem::size_of::<usize>()) as u64;
            self.source_records = source_records;
        }
    }

    /// 已分配Vec/槽数组与共享ID文本，不含HashMap/Arc头和内部材质/名称动态载荷。
    pub(in crate::canvas_wgpu::scene) const fn capacity_bytes(&self) -> u64 {
        self.cached_capacity_bytes
    }
}
