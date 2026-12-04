//! 涂层Uniform在业务提交前收费；弱索引复用只强持实际同版owner。
use super::super::{MaterialBindingKey, MaterialGpuCache, TextureQualityView};
use super::{CoatSamplingKey, CoatSamplingOwner};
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
pub(in crate::canvas_wgpu::scene::materials) struct CoatBindingPlan {
    keys: HashMap<MaterialBindingKey, CoatSamplingKey>,
    owners: HashMap<CoatSamplingKey, Admission>,
    layout: Arc<[[u32; 44]]>,
}
enum Admission {
    Ready(Arc<CoatSamplingOwner>),
    Reserved(Option<ResourceLease>),
}
impl CoatBindingPlan {
    pub(in crate::canvas_wgpu::scene::materials) fn plan(
        cache: Option<&MaterialGpuCache>,
        batches: &[SceneBatch],
        budget: &ResourceBudget,
        future: Option<TextureQualityView<'_>>,
    ) -> Result<Self, CanvasRenderError> {
        let keys = batches
            .iter()
            .filter(|b| b.material_key.coated())
            .map(|b| {
                let textures = b
                    .material_key
                    .textures()
                    .clearcoat
                    .expect("活跃涂层必须有独立三槽描述");
                let flags = future.map_or_else(
                    || {
                        cache.map_or(0, |c| {
                            c.textures
                                .normal_statistics_flags(textures.normal.as_deref())
                        })
                    },
                    |v| {
                        textures
                            .normal
                            .as_ref()
                            .and_then(|n| v.normal_statistics_flags.get(n))
                            .copied()
                            .unwrap_or(0)
                    },
                );
                let key = CoatSamplingKey::resolve(
                    &textures,
                    future,
                    cache.map(|c| &c.textures),
                    b.material_key.derivative_coat_normal(),
                    flags,
                );
                (b.material_key.clone(), key)
            })
            .collect::<HashMap<_, _>>();
        let unique = keys.values().copied().collect::<HashSet<_>>();
        let reused = unique
            .iter()
            .filter_map(|k| {
                cache
                    .and_then(|c| c.coating.get(k))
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
            .map(CoatSamplingKey::signature)
            .collect::<Vec<_>>();
        layout.sort_unstable();
        let layout = cache
            .filter(|c| c.coating_layout.as_ref() == layout.as_slice())
            .map_or_else(|| Arc::from(layout), |c| c.coating_layout.clone());
        Ok(Self {
            keys,
            owners,
            layout,
        })
    }
    pub(in crate::canvas_wgpu::scene::materials) fn key(
        &self,
        key: &MaterialBindingKey,
    ) -> Option<CoatSamplingKey> {
        self.keys.get(key).copied()
    }
    pub(in crate::canvas_wgpu::scene::materials) fn take(
        &mut self,
        key: &MaterialBindingKey,
        device: &wgpu::Device,
    ) -> (Option<Arc<CoatSamplingOwner>>, u64) {
        let Some(key) = self.key(key) else {
            return (None, 0);
        };
        let entry = self.owners.get_mut(&key).unwrap();
        match entry {
            Admission::Ready(owner) => (Some(owner.clone()), 0),
            Admission::Reserved(lease) => {
                let owner = CoatSamplingOwner::create(device, key, lease.take().unwrap());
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
