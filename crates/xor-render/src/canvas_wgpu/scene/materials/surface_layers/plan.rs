//! 表面三槽Uniform在业务提交前收费；弱索引复用只强持实际同版owner。
use super::super::{MaterialBindingKey, MaterialGpuCache, TextureQualityView};
use super::{LayerSamplingKey, LayerSamplingOwner};
use crate::canvas_wgpu::{
    resource_budget::{ResourceBudget, ResourceBudgetError, ResourceLease},
    scene::mesh::SceneBatch,
    CanvasRenderError,
};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};
#[derive(Default)]
pub(in crate::canvas_wgpu::scene::materials) struct LayerBindingPlan {
    keys: HashMap<MaterialBindingKey, LayerSamplingKey>,
    owners: HashMap<LayerSamplingKey, Admission>,
    layout: Arc<[[u32; 44]]>,
    graph: Arc<[crate::production::MaterialGraphSurfaceSampling]>,
}
enum Admission {
    Ready(Arc<LayerSamplingOwner>),
    Reserved(Option<ResourceLease>),
}
impl LayerBindingPlan {
    pub(in crate::canvas_wgpu::scene::materials) fn plan(
        cache: Option<&MaterialGpuCache>,
        batches: &[SceneBatch],
        budget: &ResourceBudget,
        future: Option<TextureQualityView<'_>>,
    ) -> Result<Self, CanvasRenderError> {
        let keys = batches
            .iter()
            .filter(|b| b.material_key.surface_layers())
            .map(|b| {
                let textures = &b.material_key.layers;
                let key = LayerSamplingKey::resolve(textures, future, cache.map(|c| &c.textures));
                (b.material_key.clone(), key)
            })
            .collect::<HashMap<_, _>>();
        let unique = keys.values().copied().collect::<HashSet<_>>();
        let reused = unique
            .iter()
            .filter_map(|k| {
                cache
                    .and_then(|c| c.layers.get(k))
                    .and_then(std::sync::Weak::upgrade)
                    .map(|v| (*k, v))
            })
            .collect::<HashMap<_, _>>();
        let bytes = u64::try_from(unique.len() - reused.len())
            .ok()
            .and_then(|n| n.checked_mul(176))
            .ok_or_else(|| {
                super::super::planning::budget_error(ResourceBudgetError::ArithmeticOverflow, 0)
            })?;
        let mut reservation = budget
            .reserve(bytes)
            .map_err(|e| super::super::planning::budget_error(e, bytes))?;
        let mut owners = HashMap::new();
        for key in &unique {
            owners.insert(
                *key,
                match reused.get(key) {
                    Some(v) => Admission::Ready(v.clone()),
                    None => Admission::Reserved(Some(
                        reservation
                            .lease(176)
                            .map_err(|e| super::super::planning::budget_error(e, bytes))?,
                    )),
                },
            );
        }
        let mut layout = unique
            .into_iter()
            .map(LayerSamplingKey::signature)
            .collect::<Vec<_>>();
        layout.sort_unstable();
        let layout = cache
            .filter(|c| c.layers_layout.as_ref() == layout.as_slice())
            .map_or_else(|| Arc::from(layout), |c| c.layers_layout.clone());
        let mut graph = owners
            .iter()
            .map(|(key, v)| {
                let l = match v {
                    Admission::Ready(v) => &v.lease,
                    Admission::Reserved(v) => v.as_ref().unwrap(),
                };
                crate::production::MaterialGraphSurfaceSampling {
                    allocation_id: l.id(),
                    logical_bytes: l.bytes(),
                    content: key.signature(),
                }
            })
            .collect::<Vec<_>>();
        graph.sort_by_key(|v| v.allocation_id);
        let graph = cache
            .filter(|c| c.layers_graph.as_ref() == graph.as_slice())
            .map_or_else(|| Arc::from(graph), |c| c.layers_graph.clone());
        Ok(Self {
            graph,
            keys,
            owners,
            layout,
        })
    }
    pub(in crate::canvas_wgpu) fn graph(
        &self,
    ) -> &Arc<[crate::production::MaterialGraphSurfaceSampling]> {
        &self.graph
    }
    pub(in crate::canvas_wgpu::scene) fn graph_buffers(
        &self,
    ) -> Arc<[crate::production::MaterialGraphSurfaceSampling]> {
        self.graph.clone()
    }
    pub(in crate::canvas_wgpu::scene::materials) fn key(
        &self,
        key: &MaterialBindingKey,
    ) -> Option<LayerSamplingKey> {
        self.keys.get(key).copied()
    }
    pub(in crate::canvas_wgpu::scene::materials) fn take(
        &mut self,
        key: &MaterialBindingKey,
        device: &wgpu::Device,
    ) -> (Option<Arc<LayerSamplingOwner>>, u64) {
        let Some(key) = self.key(key) else {
            return (None, 0);
        };
        let entry = self.owners.get_mut(&key).unwrap();
        match entry {
            Admission::Ready(owner) => (Some(owner.clone()), 0),
            Admission::Reserved(lease) => {
                let owner = LayerSamplingOwner::create(device, key, lease.take().unwrap());
                *entry = Admission::Ready(owner.clone());
                (Some(owner), 176)
            }
        }
    }
    pub(in crate::canvas_wgpu::scene::materials) fn layout(&self) -> &Arc<[[u32; 44]]> {
        &self.layout
    }
    pub(in crate::canvas_wgpu::scene::materials) fn assert_consumed(&self) {
        assert!(self
            .owners
            .values()
            .all(|v| matches!(v, Admission::Ready(_))));
    }
}
