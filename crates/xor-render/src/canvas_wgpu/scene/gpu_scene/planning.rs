//! 结构/来源变化共用装配算法；当前与权威恢复只替换 CPU 基线。
mod base;
#[cfg(test)]
mod tests;
use super::super::{bounds::SceneBounds, mesh::SceneMesh};
use super::identity::ObjectKey;
use super::{GpuScenePlan, GpuSceneTables, ObjectAppearance, ObjectTransform};
use crate::canvas_scene::CanvasSceneSnapshot;
use crate::canvas_wgpu::CanvasRenderError;
use base::PlanningBase;
use std::collections::HashMap;

impl GpuSceneTables {
    pub(in crate::canvas_wgpu::scene) fn plan(
        &self,
        device: &wgpu::Device,
        scene: &CanvasSceneSnapshot,
        mesh: &SceneMesh,
        bounds: &SceneBounds,
    ) -> Result<super::BudgetedGpuScenePlan, CanvasRenderError> {
        PlanningBase::current(self)
            .plan(&device.limits(), scene, mesh, bounds)?
            .admit_buffer_budget(&self.budget, false)
    }
}

impl GpuScenePlan {
    pub(in crate::canvas_wgpu::scene) fn planned_bounds_capacity(
        &self,
        current: u64,
    ) -> Option<u64> {
        self.bounds
            .as_ref()
            .map(|plan| plan.table.planned_capacity(current))
    }

    /// 表行数保持对象域与source draw域分离；不遍历或复制完整场景。
    pub(in crate::canvas_wgpu::scene) fn lod_input_rows(&self) -> [u64; 3] {
        [
            self.metadata.values.len() as u64,
            self.references.values.len() as u64,
            self.bounds
                .as_ref()
                .map_or(0, |plan| plan.table.values.len() as u64),
        ]
    }

    /// transforms/appearances/references/metadata/materials 的未来物理容量。
    /// current 来自真实 Buffer.size；恢复调用方必须传固定空基线。
    pub(in crate::canvas_wgpu::scene) fn planned_capacities(&self, current: [u64; 5]) -> [u64; 5] {
        [
            self.transforms.planned_capacity(current[0]),
            self.appearances.planned_capacity(current[1]),
            self.references.planned_capacity(current[2]),
            self.metadata.planned_capacity(current[3]),
            self.materials.planned_capacity(current[4]),
        ]
    }

    pub(in crate::canvas_wgpu::scene) fn plan_initial(
        limits: &wgpu::Limits,
        visibility: bool,
        scene: &CanvasSceneSnapshot,
        mesh: &SceneMesh,
        bounds: &SceneBounds,
    ) -> Result<Self, CanvasRenderError> {
        PlanningBase::initial(visibility).plan(limits, scene, mesh, bounds)
    }
}

impl PlanningBase<'_> {
    fn plan(
        self,
        limits: &wgpu::Limits,
        scene: &CanvasSceneSnapshot,
        mesh: &SceneMesh,
        bounds: &SceneBounds,
    ) -> Result<GpuScenePlan, CanvasRenderError> {
        let mut identities = self.identities;
        let keys = scene
            .objects
            .iter()
            .map(|object| ObjectKey::Object(object.id.as_str().into()))
            .chain(
                mesh.gizmo_instances
                    .iter()
                    .map(|(_, id)| ObjectKey::Gizmo(id.as_str().into())),
            )
            .collect();
        identities.synchronize(keys)?;
        // 完整源包含隐藏/拾取代理；即使没有绘制引用也必须刷新对象交互状态。
        for object in &scene.objects {
            let id = identities.keys[&ObjectKey::Object(object.id.as_str().into())];
            identities.metadata[id.slot as usize].reserved =
                u32::from(object.hovered) | (u32::from(object.selected) << 1);
            identities.metadata[id.slot as usize].layer_data = [
                object.layers.bits(),
                object.lighting_layers.bits(),
                object.shadow_caster_policy.metadata_flags(object.visible),
                0,
            ];
        }
        let mut material_slots = self.material_slots;
        let (parameters, material_values) = material_slots
            .synchronize(&mesh.material_parameters, self.materials.values.to_vec())?;
        let count = identities.metadata.len();
        let mut transforms = self.transforms.values.to_vec();
        let mut appearances = self.appearances.values.to_vec();
        transforms.resize(count, ObjectTransform::default());
        appearances.resize(count, ObjectAppearance::default());
        let gizmos: HashMap<_, _> = mesh
            .gizmo_instances
            .iter()
            .map(|(slot, id)| (*slot as usize, id))
            .collect();
        let mut references = Vec::with_capacity(mesh.instances.len());
        for (draw, instance) in mesh.instances.iter().enumerate() {
            let key = if let Some(id) = &mesh.instance_objects[draw] {
                ObjectKey::Object(id.as_str().into())
            } else {
                ObjectKey::Gizmo(
                    gizmos
                        .get(&draw)
                        .expect("工具实例必须有独立锚点身份")
                        .as_str()
                        .into(),
                )
            };
            let mut id = identities.keys[&key];
            id.material_slot = parameters[mesh.instance_materials[draw] as usize];
            material_slots.counts[id.material_slot as usize] += 1;
            transforms[id.slot as usize] = ObjectTransform::from(*instance);
            appearances[id.slot as usize] = ObjectAppearance::from(*instance);
            identities.metadata[id.slot as usize].reserved = instance.interaction_flags();
            identities.metadata[id.slot as usize].layer_data = instance.layer_data;
            references.push(id);
        }
        for object in &scene.objects {
            let reference = identities.keys[&ObjectKey::Object(object.id.as_str().into())];
            identities.metadata[reference.slot as usize].layer_data[3] = mesh.hlod.role(&object.id);
        }
        Ok(GpuScenePlan {
            bounds: self
                .bounds
                .as_ref()
                .map(|table| table.plan(limits, &identities, bounds))
                .transpose()?,
            transforms: self.transforms.plan(limits, transforms)?,
            appearances: self.appearances.plan(limits, appearances)?,
            references: self.references.plan(limits, references)?,
            metadata: self.metadata.plan(limits, identities.metadata.clone())?,
            materials: self.materials.plan(limits, material_values)?,
            material_slots,
            identities,
        })
    }
}
