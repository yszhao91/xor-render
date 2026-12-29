//! 控制源附着原材质Owner；不重新上传高度/细法线，不建立第二资源缓存。
use super::{MaterialBindingKey, MaterialGpuCache};
use crate::{
    canvas_wgpu::{
        resource_budget::ResourceBudget,
        scene::{
            mesh::SceneBatch,
            pipeline::ScenePipelines,
            terrain::control::{self, ControlPlan, ControlRequest},
        },
        uploads::FrameUploads,
        CanvasRenderError,
    },
    production::RenderTerrainControlAsset,
};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};
impl MaterialGpuCache {
    pub(in crate::canvas_wgpu::scene) fn plan_terrain_controls(
        cache: Option<&Self>,
        batches: &[SceneBatch],
        assets: &HashMap<String, RenderTerrainControlAsset>,
        budget: &ResourceBudget,
        limits: &wgpu::Limits,
    ) -> Result<ControlPlan, CanvasRenderError> {
        let mut seen = HashSet::new();
        let mut requests = Vec::new();
        for batch in batches {
            let Some(key) = batch.material_key.control_key() else {
                continue;
            };
            if !seen.insert(key.clone()) {
                continue;
            }
            let source = assets
                .get(&key.asset_key)
                .filter(|a| control::ControlSourceKey::from_asset(a) == *key)
                .ok_or(CanvasRenderError::InvalidSceneMaterial {
                    reason: "Control冷目录身份/完整摘要不一致",
                })?;
            let ready = cache.and_then(|c| {
                c.materials
                    .values()
                    .find_map(|m| m.control.as_ref().filter(|o| o.key == *key).cloned())
            });
            let previous = if ready.is_none() {
                cache.and_then(|c| {
                    c.materials
                        .values()
                        .filter_map(|m| m.control.as_ref())
                        .filter(|o| {
                            o.key.asset_key == key.asset_key
                                && o.key.dimensions == key.dimensions
                                && o.key.version == key.version
                        })
                        .max_by_key(|o| o.key.revision)
                        .cloned()
                })
            } else {
                None
            };
            requests.push(ControlRequest {
                previous,
                key: key.clone(),
                source: source.source().clone(),
                ready,
            });
        }
        ControlPlan::plan(requests, budget, limits)
    }
    /// 所有PSO已由原整帧事务发布，此处只消费其对应53槽布局。
    pub(in crate::canvas_wgpu::scene) fn prepare_control_bindings(
        &mut self,
        device: &wgpu::Device,
        pipelines: &ScenePipelines,
    ) -> u32 {
        let mut count = 0;
        for (key, material) in &mut self.materials {
            let Some(control) = &material.control else {
                continue;
            };
            if material.control_bind_group.is_some() {
                continue;
            }
            let layout = pipelines
                .control_material_layout(0)
                .expect("实际控制PSO必须先于资源绑定发布");
            let parameters = self.parameters.as_ref().map_or_else(
                || material._uniform.as_ref().expect("属性参数Owner已准备"),
                |p| &p.buffer,
            );
            let (mut entries, _) = super::bindings::binding_entries(
                (
                    parameters,
                    &material.sampling,
                    &material.named,
                    material.named_descriptor,
                ),
                &self.textures,
                &key.textures(),
                self.parameters.is_some(),
            );
            entries.retain(|e| e.binding != 50 && e.binding != 51);
            let fallback = self
                .textures
                .binding(None, super::super::textures::TextureFallback::FlatNormal);
            entries.extend(super::super::terrain::surface_normals::entries(
                material.normal.as_deref(),
                fallback.view,
                &material.sampling.buffer,
            ));
            entries.push(control::entry(control));
            material.control_bind_group =
                Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Xor 同源地形控制53槽材质"),
                    layout,
                    entries: &entries,
                }));
            count += 1;
        }
        count
    }
    /// Main/AOV控制族读者显式持同一Control租约；基础Shadow不读该槽。
    pub(in crate::canvas_wgpu::scene) fn control_bind_group_with_resources<'a>(
        &'a self,
        key: &MaterialBindingKey,
        uploads: &mut FrameUploads<'_>,
    ) -> &'a wgpu::BindGroup {
        self.bind_group_with_resources(key, uploads);
        let material = self.materials.get(key).expect("原材质绑定已准备");
        material
            .control
            .as_ref()
            .expect("Control来源已准入")
            .retain(uploads);
        material
            .control_bind_group
            .as_ref()
            .expect("Control PSO/BG同次已发布")
    }
    pub(super) fn refresh_control_capacity(&mut self) {
        let mut entries = HashMap::new();
        for material in self.materials.values() {
            if let Some(owner) = &material.control {
                entries
                    .entry(owner.key.clone())
                    .or_insert_with(|| control::ControlGraphEntry::ready(owner));
            }
        }
        let mut entries = entries.into_values().collect::<Vec<_>>();
        entries.sort_unstable_by(|a, b| a.texture.key.cmp(&b.texture.key));
        self.control_capacity = entries
            .iter()
            .map(|e| e.texture.logical_bytes().expect("同实资源合法布局"))
            .sum();
        self.control_count = entries.len() as u32;
        self.control_graph = entries.into();
        (self.control_texture_graph, self.control_physical_graph) = control::current(
            self.textures.residency_directory(),
            self.textures.physical_graph_plan(),
            &self.control_graph,
        );
    }
    pub(in crate::canvas_wgpu::scene) fn control_graph(
        &self,
    ) -> &Arc<[control::ControlGraphEntry]> {
        &self.control_graph
    }
}
