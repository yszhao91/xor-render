//! 高光Uniform在业务提交前收费；弱索引复用只强持实际同版owner。
use super::super::{MaterialBindingKey, MaterialGpuCache, TextureQualityView};
use super::{SpecSamplingKey, SpecSamplingOwner};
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
pub(in crate::canvas_wgpu::scene::materials) struct SpecBindingPlan {
    keys: HashMap<MaterialBindingKey, SpecSamplingKey>,
    owners: HashMap<SpecSamplingKey, Admission>,
    layout: Arc<[[u32; 32]]>,
}
enum Admission {
    Ready(Arc<SpecSamplingOwner>),
    Reserved(Option<ResourceLease>),
}
impl SpecBindingPlan {
    pub(in crate::canvas_wgpu::scene::materials) fn plan(
        cache: Option<&MaterialGpuCache>,
        batches: &[SceneBatch],
        budget: &ResourceBudget,
        future: Option<TextureQualityView<'_>>,
    ) -> Result<Self, CanvasRenderError> {
        let keys = batches
            .iter()
            .filter(|b| b.material_key.specular_textured())
            .map(|b| {
                let textures = b
                    .material_key
                    .textures()
                    .specular
                    .expect("有贴图的高光族必须有两槽描述");
                let key = SpecSamplingKey::resolve(&textures, future, cache.map(|c| &c.textures));
                (b.material_key.clone(), key)
            })
            .collect::<HashMap<_, _>>();
        let unique = keys.values().copied().collect::<HashSet<_>>();
        let reused = unique
            .iter()
            .filter_map(|k| {
                cache
                    .and_then(|c| c.specular.get(k))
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
            .map(SpecSamplingKey::signature)
            .collect::<Vec<_>>();
        layout.sort_unstable();
        let layout = cache
            .filter(|c| c.specular_layout.as_ref() == layout.as_slice())
            .map_or_else(|| Arc::from(layout), |c| c.specular_layout.clone());
        Ok(Self {
            keys,
            owners,
            layout,
        })
    }
    pub(in crate::canvas_wgpu::scene::materials) fn key(
        &self,
        key: &MaterialBindingKey,
    ) -> Option<SpecSamplingKey> {
        self.keys.get(key).copied()
    }
    pub(in crate::canvas_wgpu::scene::materials) fn take(
        &mut self,
        key: &MaterialBindingKey,
        device: &wgpu::Device,
    ) -> (Option<Arc<SpecSamplingOwner>>, u64) {
        let Some(key) = self.key(key) else {
            return (None, 0);
        };
        let entry = self.owners.get_mut(&key).unwrap();
        match entry {
            Admission::Ready(owner) => (Some(owner.clone()), 0),
            Admission::Reserved(lease) => {
                let owner = SpecSamplingOwner::create(device, key, lease.take().unwrap());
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
