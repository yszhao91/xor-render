//! 冷绑定准入前同时验证实际未来采样与用途。
use super::*;
impl MaterialBindingPlan {
    pub(in crate::canvas_wgpu::scene) fn glass_graph_buffers(
        &self,
    ) -> std::sync::Arc<[crate::production::GlassGraphBuffer]> {
        self.glass.graph_buffers()
    }
    pub(in crate::canvas_wgpu) fn surface_sampling_graph(
        &self,
    ) -> &std::sync::Arc<[crate::production::MaterialGraphSurfaceSampling]> {
        self.layers.graph()
    }
    /// 资产替换会清绑定缓存，权威恢复会清参数owner，二者必须force_rebuild。
    pub(in crate::canvas_wgpu::scene) fn plan(
        cache: Option<&MaterialGpuCache>,
        batches: &[SceneBatch],
        storage: bool,
        force_rebuild: bool,
        budget: &ResourceBudget,
        future_quality: Option<super::super::TextureQualityView<'_>>,
    ) -> Result<Self, CanvasRenderError> {
        super::super::quality::validate_usage(cache, batches, future_quality)?;
        let sampling_keys = batches
            .iter()
            .map(|batch| {
                (
                    batch.material_key.clone(),
                    SamplingKey::resolve(
                        &batch.material.textures,
                        future_quality,
                        cache.map(|cache| &cache.textures),
                    )
                    .with_derivative_normal(batch.material_key.derivative_normal())
                    .with_normal_statistics_flags(match future_quality {
                        Some(view) => batch
                            .material
                            .textures
                            .normal
                            .as_ref()
                            .and_then(|key| view.normal_statistics_flags.get(key))
                            .copied()
                            .unwrap_or(0),
                        None => cache.map_or(0, |c| {
                            c.textures
                                .normal_statistics_flags(batch.material.textures.normal.as_deref())
                        }),
                    }),
                )
            })
            .collect::<HashMap<_, _>>();
        // 弱索引不拥有闲置费用；纯计划强持复用项，后续清理旧BG不会使其失效。
        let reused = sampling_keys
            .values()
            .filter_map(|key| {
                cache
                    .and_then(|cache| cache.sampling.get(key))
                    .and_then(std::sync::Weak::upgrade)
                    .map(|owner| (*key, owner))
            })
            .collect();
        let coating =
            super::super::coating::CoatBindingPlan::plan(cache, batches, budget, future_quality)?;
        let specular =
            super::super::specular::SpecBindingPlan::plan(cache, batches, budget, future_quality)?;
        let glass =
            super::super::glass::GlassBindingPlan::plan(cache, batches, budget, future_quality)?;
        let layers = super::super::surface_layers::LayerBindingPlan::plan(
            cache,
            batches,
            budget,
            future_quality,
        )?;
        let reusable = cache.filter(|cache| !force_rebuild && cache.parameters.is_none());
        let needed = if storage {
            HashSet::new()
        } else {
            batches
                .iter()
                .map(|batch| &batch.material_key)
                .filter(|key| {
                    reusable.is_none_or(|cache| {
                        cache.materials.get(*key).is_none_or(|material| {
                            material.sampling.key != sampling_keys[*key]
                                || material.coating.as_ref().map(|c| c.key) != coating.key(key)
                                || material.specular.as_ref().map(|s| s.key) != specular.key(key)
                                || material.glass.as_ref().map(|s| s.key) != glass.key(key)
                                || material.layers.as_ref().map(|s| s.key) != layers.key(key)
                        })
                    })
                })
                .cloned()
                .collect()
        };
        let mut plan = Self::admit_with_sampling(
            needed,
            sampling_keys,
            reused,
            storage,
            force_rebuild,
            budget,
        )?;
        if let Some(cache) =
            cache.filter(|cache| cache.sampling_layout.as_ref() == plan.sampling_layout.as_ref())
        {
            plan.sampling_layout = cache.sampling_layout.clone();
        }
        let seed = std::sync::Arc::from(vec![[0; 4]; if storage { 1 } else { 32 }]);
        let seed = cache
            .and_then(|c| c.named.as_ref())
            .map_or(seed, |o| o.cells());
        plan.plan_named(cache, seed, storage, budget, &wgpu::Limits::default())?;
        plan.coating = coating;
        plan.specular = specular;
        plan.glass = glass;
        plan.layers = layers;
        Ok(plan)
    }
}
