//! 玻璃Uniform在业务提交前收费；弱索引复用只强持实际同版owner。
use super::super::{MaterialBindingKey, MaterialGpuCache, TextureQualityView};
use super::{GlassSamplingKey, GlassSamplingOwner};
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
pub(in crate::canvas_wgpu::scene::materials) struct GlassBindingPlan {
    keys: HashMap<MaterialBindingKey, GlassSamplingKey>,
    owners: HashMap<GlassSamplingKey, Admission>,
    layout: Arc<[[u32; 32]]>,
    graph: Arc<[crate::production::GlassGraphBuffer]>,
}
enum Admission {
    Ready(Arc<GlassSamplingOwner>),
    Reserved(Option<ResourceLease>),
}
impl GlassBindingPlan {
    pub(in crate::canvas_wgpu::scene::materials) fn plan(
        cache: Option<&MaterialGpuCache>,
        batches: &[SceneBatch],
        budget: &ResourceBudget,
        future: Option<TextureQualityView<'_>>,
    ) -> Result<Self, CanvasRenderError> {
        let keys = batches
            .iter()
            .filter(|b| b.material_key.glass())
            .map(|b| {
                let textures = &b.material_key.glass;
                let key = GlassSamplingKey::resolve(textures, future, cache.map(|c| &c.textures));
                (b.material_key.clone(), key)
            })
            .collect::<HashMap<_, _>>();
        let unique = keys.values().copied().collect::<HashSet<_>>();
        let reused = unique
            .iter()
            .filter_map(|k| {
                cache
                    .and_then(|c| c.glass.get(k))
                    .and_then(std::sync::Weak::upgrade)
                    .map(|v| (*k, v))
            })
            .collect::<HashMap<_, _>>();
        let bytes = u64::try_from(unique.len() - reused.len())
            .ok()
            .and_then(|n| n.checked_mul(128))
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
                            .lease(128)
                            .map_err(|e| super::super::planning::budget_error(e, bytes))?,
                    )),
                },
            );
        }
        let mut layout = unique
            .into_iter()
            .map(GlassSamplingKey::signature)
            .collect::<Vec<_>>();
        layout.sort_unstable();
        let layout = cache
            .filter(|c| c.glass_layout.as_ref() == layout.as_slice())
            .map_or_else(|| Arc::from(layout), |c| c.glass_layout.clone());
        let mut graph = owners
            .values()
            .map(|v| {
                let l = match v {
                    Admission::Ready(v) => &v.lease,
                    Admission::Reserved(v) => v.as_ref().unwrap(),
                };
                crate::production::GlassGraphBuffer {
                    allocation_id: l.id(),
                    logical_bytes: l.bytes(),
                    stride: 128,
                }
            })
            .collect::<Vec<_>>();
        graph.sort_by_key(|v| v.allocation_id);
        let graph = cache
            .filter(|c| c.glass_graph.as_ref() == graph.as_slice())
            .map_or_else(|| Arc::from(graph), |c| c.glass_graph.clone());
        Ok(Self {
            graph,
            keys,
            owners,
            layout,
        })
    }
    pub(in crate::canvas_wgpu::scene) fn graph_buffers(
        &self,
    ) -> Arc<[crate::production::GlassGraphBuffer]> {
        self.graph.clone()
    }
    pub(in crate::canvas_wgpu::scene::materials) fn key(
        &self,
        key: &MaterialBindingKey,
    ) -> Option<GlassSamplingKey> {
        self.keys.get(key).copied()
    }
    pub(in crate::canvas_wgpu::scene::materials) fn take(
        &mut self,
        key: &MaterialBindingKey,
        device: &wgpu::Device,
    ) -> (Option<Arc<GlassSamplingOwner>>, u64) {
        let Some(key) = self.key(key) else {
            return (None, 0);
        };
        let entry = self.owners.get_mut(&key).unwrap();
        match entry {
            Admission::Ready(owner) => (Some(owner.clone()), 0),
            Admission::Reserved(lease) => {
                let owner = GlassSamplingOwner::create(device, key, lease.take().unwrap());
                *entry = Admission::Ready(owner.clone());
                (Some(owner), 128)
            }
        }
    }
    pub(in crate::canvas_wgpu::scene::materials) fn layout(&self) -> &Arc<[[u32; 32]]> {
        &self.layout
    }
    pub(in crate::canvas_wgpu::scene::materials) fn assert_consumed(&self) {
        assert!(self
            .owners
            .values()
            .all(|v| matches!(v, Admission::Ready(_))));
    }
}
