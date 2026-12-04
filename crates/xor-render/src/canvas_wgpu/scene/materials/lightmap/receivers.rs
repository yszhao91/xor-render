//! 一次冷证明目录；相机/选择稳定帧只借此计划，不逐帧重新散列世界源。
use super::LightmapBindingKey;
use crate::{
    canvas_scene::{CanvasLightmapState, CanvasSceneSnapshot, qualify_lightmap_receiver},
    canvas_wgpu::CanvasRenderError,
    production::RenderAssetSnapshot,
};
use std::collections::{HashMap, HashSet};
pub(in crate::canvas_wgpu) type LightmapReceiverStats = crate::production::LightmapFrameDiagnostics;
pub(in crate::canvas_wgpu) struct LightmapReceiverPlan {
    ready: HashMap<String, LightmapBindingKey>,
    pub stats: LightmapReceiverStats,
    pub(super) non_cad: bool,
}
impl LightmapReceiverPlan {
    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn new(
        scene: &CanvasSceneSnapshot,
        assets: &RenderAssetSnapshot,
        current_source: Option<xor_asset::LightmapBakeSourceProof>,
        full_sampling: bool,
    ) -> Result<Self, CanvasRenderError> {
        Self::new_with_lods(scene, assets, current_source, full_sampling, false)
    }
    pub(in crate::canvas_wgpu) fn new_with_lods(
        scene: &CanvasSceneSnapshot,
        assets: &RenderAssetSnapshot,
        current_source: Option<xor_asset::LightmapBakeSourceProof>,
        full_sampling: bool,
        lod_enabled: bool,
    ) -> Result<Self, CanvasRenderError> {
        let mut plan = Self {
            ready: HashMap::new(),
            stats: Default::default(),
            non_cad: true,
        };
        if !scene.objects.iter().any(|o| o.lightmap.is_some()) {
            return Ok(plan);
        }
        let meshes = assets
            .meshes
            .iter()
            .map(|m| (m.key.as_str(), m))
            .collect::<HashMap<_, _>>();
        let catalog =
            crate::production::MeshLodAssetCatalog::new(&assets.meshes, &assets.mesh_lods)
                .map_err(|_| Self::invalid("__xor_lightmap_lod", "Lightmap实际LOD目录无效"))?;
        let mut ids = HashSet::new();
        for object in scene.objects.iter().filter(|o| o.lightmap.is_some()) {
            if !ids.insert(&object.id) {
                return Err(Self::invalid(&object.id, "Lightmap对象id重复"));
            }
            plan.stats.requested += 1;
            if object.wind.as_ref().is_some_and(|w| w.enabled) {
                plan.stats.unsupported += 1;
                continue;
            }
            if object.wind.is_some_and(|w| w.enabled) {
                plan.stats.unsupported += 1;
                continue;
            }
            let binding = object.lightmap.as_ref().unwrap();
            binding
                .validate()
                .map_err(|_| Self::invalid(&object.id, "Lightmap作者绑定无效"))?;
            let Some(asset) = assets.lightmap(&binding.asset_key) else {
                plan.stats.missing += 1;
                continue;
            };
            let Some(proof) = current_source else {
                plan.stats.stale += 1;
                continue;
            };
            let mesh = object
                .mesh_asset
                .as_deref()
                .and_then(|key| meshes.get(key).copied());
            let Some(mesh) = mesh else {
                plan.stats.unsupported += 1;
                continue;
            };
            let mut state = qualify_lightmap_receiver(binding, &object.id, asset, mesh, proof)
                .map_err(|_| Self::invalid(&object.id, "Lightmap不是同manifest/proof的receiver"))?;
            if state == CanvasLightmapState::Ready && lod_enabled {
                let chain = catalog
                    .resolve(&mesh.key)
                    .map_err(|_| Self::invalid(&object.id, "Lightmap实际LOD目录无效"))?;
                if let Some(chain) = chain {
                    for layer in chain.meshes() {
                        if qualify_lightmap_receiver(binding, &object.id, asset, layer, proof)
                            .map_err(|_| Self::invalid(&object.id, "Lightmap实际LOD绑定无效"))?
                            != CanvasLightmapState::Ready
                        {
                            state = CanvasLightmapState::Unsupported;
                            break;
                        }
                    }
                }
            }
            match state {
                CanvasLightmapState::Ready if full_sampling => {
                    plan.ready
                        .insert(object.id.clone(), LightmapBindingKey::new(binding, asset));
                    plan.stats.ready += 1;
                }
                CanvasLightmapState::Stale => plan.stats.stale += 1,
                _ => plan.stats.unsupported += 1,
            }
        }
        Ok(plan)
    }
    /// 在原冷mesh装配之后限缩到真实diffuse子域，统计不把Unlit/全金属假称Ready。
    pub(in crate::canvas_wgpu::scene) fn filter_actual_mesh(
        &mut self,
        mesh: &crate::canvas_wgpu::scene::mesh::SceneMesh,
    ) {
        let active = mesh
            .instance_objects
            .iter()
            .zip(&mesh.instance_materials)
            .filter_map(|(id, slot)| {
                (mesh.material_parameters[*slot as usize].optics[3] == 1.0)
                    .then_some(id.as_deref())
                    .flatten()
            })
            .collect::<HashSet<_>>();
        let previous = self.ready.len();
        self.ready.retain(|id, _| active.contains(id.as_str()));
        self.stats.ready = self.ready.len() as u32;
        self.stats.unsupported += (previous - self.ready.len()) as u32;
    }
    pub(in crate::canvas_wgpu::scene) fn binding(&self, id: &str) -> Option<&LightmapBindingKey> {
        self.ready.get(id)
    }
    pub(in crate::canvas_wgpu) fn demanded_keys(&self) -> impl Iterator<Item = &str> {
        self.ready.values().map(|v| v.key.as_str())
    }
    fn invalid(id: &str, reason: &'static str) -> CanvasRenderError {
        CanvasRenderError::InvalidSceneInstance {
            object_id: id.into(),
            reason,
        }
    }
}
