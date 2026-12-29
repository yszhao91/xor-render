//! 同次准入的一份更新计划。缓存判定在投影筛选前完成，提交权仍在帧结束处。
use super::super::shadow_cascades::ShadowSliceKey;
use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::canvas_wgpu::scene) enum Selection {
    #[default]
    Full,
    Cached,
    Windows([u32; 4]),
}

pub(in crate::canvas_wgpu::scene) struct LayerWork {
    pub(super) key: ShadowSliceKey,
    pub(super) matrix: Option<[[f32; 4]; 4]>,
    // None 为整层清除。空列表无需提交，两个半开矩形分别重放。
    pub(super) clips: Option<[Option<region::Rect>; 2]>,
    pub(super) size: u32,
}

impl LayerWork {
    fn selection(&self) -> Selection {
        let Some(clips) = self.clips else {
            return Selection::Full;
        };
        if clips.iter().all(Option::is_none) {
            return Selection::Cached;
        }
        // 用原扫描表的四个保留字传递两组 xy。下界向下、上界向上取整，避免窄域消失。
        let mut words = [0; 4];
        for (dst, rect) in words
            .as_chunks_mut::<2>()
            .0
            .iter_mut()
            .zip(clips.into_iter().flatten())
        {
            if self.size == 0 {
                return Selection::Full;
            }
            let [x0, y0, x1, y1] = rect.ndc(self.size).map(|v| (v + 1.) * (65535. / 2.));
            dst[0] = x0.floor() as u32 | ((y0.floor() as u32) << 16);
            dst[1] = x1.ceil() as u32 | ((y1.ceil() as u32) << 16);
        }
        Selection::Windows(words)
    }
}

impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn prepare_shadow_work(
        &mut self,
        uploads: &mut FrameUploads<'_>,
        views: &crate::canvas_wgpu::views::FrameViewsPlan,
        routes: &mut [super::super::shadow_casters::ShadowCasterRouteInput],
    ) -> Vec<LayerWork> {
        if !self
            .graph
            .passes()
            .contains(&crate::production::ProductionPass::ShadowMap)
        {
            return Vec::new();
        }
        self.prepare_receiver_bands(views, routes);
        let plan = self.plan_shadows(uploads, views, routes);
        if !routes.is_empty()
            && self
                .pipelines
                .split
                .as_ref()
                .is_none_or(|p| p.layer_windows)
        {
            assert_eq!(routes.len(), plan.len());
            for (route, layer) in routes.iter_mut().zip(&plan) {
                assert_eq!(route.key, layer.key);
                if Some(route.light_view_projection) == layer.matrix {
                    route.selection = layer.selection();
                }
            }
        }
        plan
    }
    pub(super) fn plan_shadows(
        &mut self,
        uploads: &mut FrameUploads<'_>,
        views: &crate::canvas_wgpu::views::FrameViewsPlan,
        routes: &[super::super::shadow_casters::ShadowCasterRouteInput],
    ) -> Vec<LayerWork> {
        let mut plan = Vec::new();
        let frame = self.shadow_cache_frame;
        let owner = std::sync::Arc::clone(&self.shadow_cache_owner);
        let mut candidate = self.pending_shadow_cache.take();
        for (slot, family) in self.shadow_families.families().enumerate() {
            let projection = views
                .views()
                .iter()
                .find(|v| v.output_slot == family.representative_view)
                .map(|v| {
                    super::super::view_params::columns(
                        self.lighting.resolved_view_directional(v.camera).1,
                    )
                });
            let signature = frame.and_then(|frame| {
                self.shadow_cache_signature(family, slot as u32, projection, views, frame, routes)
            });
            let mut reuse = super::super::shadow_cache::LayerReuse::default();
            let deforming =
                !self.mesh.skinning.actors.is_empty()
                    || (!self.mesh.wind_recipes.is_empty()
                        && self.wind.pending.as_ref().is_none_or(|v| {
                            v.snapshot.entries.len() != self.mesh.wind_recipes.len()
                        }))
                    || !self.mesh.dynamic_draw_bounds.is_empty();
            if let (Some(signature), Some(candidate)) = (signature.as_ref(), candidate.as_mut()) {
                match super::super::shadow_cache::bypass_reason(
                    deforming,
                    frame.is_some_and(|frame| frame.textures_stable),
                ) {
                    Some(super::super::shadow_cache::ShadowCacheBypass::Dynamic) => {
                        candidate.stats.dynamic_bypasses += 1;
                    }
                    Some(super::super::shadow_cache::ShadowCacheBypass::UnstableTexture) => {
                        candidate.stats.unstable_texture_bypasses += 1;
                    }
                    None => {
                        candidate.signatures.push(signature.clone());
                        reuse = owner.reusable_layers(signature);
                        if reuse.unchanged | reuse.wind_only != 0 {
                            family.retain(uploads);
                        }
                        if reuse.unchanged != 0
                            && reuse.unchanged.count_ones() as usize == signature.layers.len()
                        {
                            candidate.stats.hits += 1;
                        } else {
                            candidate.stats.misses += 1;
                        }
                    }
                }
            }
            let family = ShadowFamilyRef {
                family_slot: slot as u32,
                ..family
            };
            for (index, layer) in family.layers().enumerate() {
                let key = layer.key();
                let matrix = if self.config.uses_shadow_cascades() {
                    self.shadow_geometry
                        .caster_routes()
                        .find(|r| r.key == key)
                        .map(|r| r.light_view_projection)
                } else {
                    projection
                };
                let size = family.resolution;
                let bit = 1u32.checked_shl(index as u32).unwrap_or(0);
                let clips = if reuse.unchanged & bit != 0 {
                    Some([None; 2])
                } else if reuse.wind_only & bit != 0 {
                    matrix.and_then(|m| {
                        if self
                            .pipelines
                            .split
                            .as_ref()
                            .is_some_and(|p| p.covered || p.final_receiver)
                        {
                            region::wind_regions(
                                &self.mesh,
                                m,
                                size,
                                reuse.changed_recipes[index],
                                signature
                                    .as_ref()
                                    .and_then(|s| s.layers.get(index)?.footprint),
                            )
                        } else {
                            region::wind_rect(&self.mesh, m, size).map(|rect| [Some(rect), None])
                        }
                    })
                } else {
                    None
                };
                plan.push(LayerWork {
                    key,
                    matrix,
                    clips,
                    size,
                });
            }
        }
        self.pending_shadow_cache = candidate;
        plan
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use region::Rect;
    fn plan(clips: Option<[Option<Rect>; 2]>, size: u32) -> Selection {
        LayerWork {
            key: ShadowSliceKey {
                family_slot: 0,
                cascade_index: 1,
            },
            matrix: None,
            clips,
            size,
        }
        .selection()
    }
    #[test]
    fn full_cached_and_two_sparse_windows_are_distinct_and_conservative() {
        assert_eq!(plan(None, 2048), Selection::Full);
        assert_eq!(plan(Some([None; 2]), 2048), Selection::Cached);
        for size in [1, 3, 2048, 8192, 16384] {
            let a = Rect {
                x: 0,
                y: size - 1,
                width: 1,
                height: 1,
            };
            let b = Rect {
                x: size - 1,
                y: 0,
                width: 1,
                height: 1,
            };
            for clips in [[None, Some(a)], [Some(b), None], [Some(a), Some(b)]] {
                let Selection::Windows(words) = plan(Some(clips), size) else {
                    panic!()
                };
                for (i, r) in clips.into_iter().flatten().enumerate() {
                    assert_ne!(words[2 * i + 1], 0);
                    for (lane, exact) in r.ndc(size).into_iter().enumerate() {
                        let v = (words[2 * i + lane / 2] >> (16 * (lane % 2))) & 65535;
                        let decoded = f64::from(v) * 2. / 65535. - 1.;
                        if lane < 2 {
                            assert!(decoded <= exact + 1e-12);
                        } else {
                            assert!(decoded >= exact - 1e-12);
                        }
                    }
                }
                if clips.contains(&None) {
                    assert_eq!(&words[2..], &[0, 0]);
                }
            }
        }
    }
}
