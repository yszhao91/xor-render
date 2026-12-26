//! 阴影逐页消费实际三角，Mask仍使用同一材质覆盖合同。
use super::{
    shadow_draw_routes::ShadowDrawRoutes,
    shadow_families::{ShadowFamilyRef, ShadowLayerRef},
    SceneRenderer,
};
use crate::{
    canvas_wgpu::uploads::FrameUploads,
    production::{RenderAlphaMode, RenderWorkStats},
};

impl SceneRenderer {
    pub(super) fn draw_shadow(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        views: &crate::canvas_wgpu::views::FrameViewsPlan,
    ) -> RenderWorkStats {
        let mut total = RenderWorkStats::default();
        let frame = self.shadow_cache_frame;
        let owner = std::sync::Arc::clone(&self.shadow_cache_owner);
        let mut candidate = self.pending_shadow_cache.take();
        for (slot, family) in self.shadow_families.families().enumerate() {
            let projection = views
                .views()
                .iter()
                .find(|v| v.output_slot == family.representative_view)
                .map(|v| {
                    super::view_params::columns(self.lighting.resolved_view_directional(v.camera).1)
                });
            let signature = frame.and_then(|frame| {
                self.shadow_cache_signature(family, slot as u32, projection, views, frame)
            });
            let mut reuse = 0;
            let deforming =
                !self.mesh.skinning.actors.is_empty()
                    || (!self.mesh.wind_recipes.is_empty()
                        && self.wind.pending.as_ref().is_none_or(|v| {
                            v.snapshot.entries.len() != self.mesh.wind_recipes.len()
                        }))
                    || !self.mesh.dynamic_draw_bounds.is_empty();
            if let (Some(signature), Some(candidate)) = (signature.as_ref(), candidate.as_mut()) {
                match super::shadow_cache::bypass_reason(
                    deforming,
                    frame.is_some_and(|frame| frame.textures_stable),
                ) {
                    Some(super::shadow_cache::ShadowCacheBypass::Dynamic) => {
                        candidate.stats.dynamic_bypasses += 1;
                    }
                    Some(super::shadow_cache::ShadowCacheBypass::UnstableTexture) => {
                        candidate.stats.unstable_texture_bypasses += 1;
                    }
                    None => {
                        candidate.signatures.push(signature.clone());
                        reuse = owner.reusable_layers(signature);
                        if reuse != 0 {
                            family.retain(uploads);
                        }
                        if reuse != 0 && reuse.count_ones() as usize == signature.layers.len() {
                            candidate.stats.hits += 1;
                            continue;
                        }
                        candidate.stats.misses += 1;
                    }
                }
            }
            let work = self.draw_shadow_family_at(
                encoder,
                uploads,
                family,
                slot as u32,
                projection,
                reuse,
            );
            total += work;
        }
        self.pending_shadow_cache = candidate;
        total
    }

    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn draw_shadow_family(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        family: ShadowFamilyRef<'_>,
    ) -> RenderWorkStats {
        let slot = self
            .shadow_families
            .families()
            .position(|f| f.lease.same_allocation(family.lease))
            .unwrap_or(0) as u32;
        self.draw_shadow_family_at(encoder, uploads, family, slot, None, 0)
    }

    fn draw_shadow_family_at(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        family: ShadowFamilyRef<'_>,
        slot: u32,
        projection: Option<[[f32; 4]; 4]>,
        reuse: u32,
    ) -> RenderWorkStats {
        let family = ShadowFamilyRef {
            family_slot: slot,
            ..family
        };
        let mut total = RenderWorkStats::default();
        for (index, layer) in family.layers().enumerate() {
            if index < 32 && reuse & (1 << index) != 0 {
                continue;
            }
            let matrix = if self.config.uses_shadow_cascades() {
                self.shadow_geometry
                    .caster_routes()
                    .find(|r| r.key == layer.key())
                    .map(|r| r.light_view_projection)
            } else {
                projection
            };
            total += self.draw_shadow_slice(encoder, uploads, family, layer, matrix);
        }
        total
    }

    fn draw_shadow_slice(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        family: ShadowFamilyRef<'_>,
        layer: ShadowLayerRef<'_>,
        projection: Option<[[f32; 4]; 4]>,
    ) -> RenderWorkStats {
        debug_assert_eq!(family.view.texture().width(), family.resolution);
        debug_assert_eq!(family.view.texture().height(), family.resolution);
        layer.retain(uploads);
        #[cfg(test)]
        eprintln!("实际Shadow layer开始：{:?}", layer.key());
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Xor directional shadow pass"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: layer.view(),
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        // 场景清空亦须实际清深度；不能沿旧帧残留遮挡体。
        if self.mesh.indices.is_empty() || !self.lighting.has_directional_shadow() {
            return Default::default();
        }
        self.uniform_bind_group.retain_resources(uploads);
        pass.set_bind_group(
            0,
            self.uniform_bind_group.gpu(),
            &[self.view_uniforms.offset(family.representative_view)],
        );
        self.bind_instance_attributes(&mut pass, uploads);
        let mut work = RenderWorkStats {
            resource_bind_calls: 1,
            ..Default::default()
        };
        let casters = self
            .shadow_casters
            .as_ref()
            .filter(|_| self.shadow_casters_active);
        let grouped = casters.is_some() && self.indirect_index_mode.global_first_instance();
        let mut bindings = super::draw_routes::RasterBindings::default();
        let mut wind = None;
        for route in ShadowDrawRoutes::for_light(&self.mesh, grouped, projection) {
            let physical_bin = route.bins.start as usize;
            let batch = &self.mesh.batches[route.base_batch];
            let geometry = route.geometry;
            let masked = batch.material.surface.alpha_mode == RenderAlphaMode::Mask;
            let pipelines = if masked {
                &self.pipelines.mask_shadow
            } else {
                &self.pipelines.shadow
            };
            let author = masked
                .then(|| {
                    self.author_mask_shadow_pipeline(
                        batch,
                        casters.is_some(),
                        false,
                        self.skin_mirrored(route.base_batch, batch.mirrored),
                        uploads,
                    )
                })
                .flatten();
            let pipeline = if let Some(author) = author {
                author
            } else if batch.wind_recipe.is_some() {
                self.wind_shadow_pipeline(
                    masked,
                    casters.is_some(),
                    false,
                    batch.double_sided,
                    self.skin_mirrored(route.base_batch, batch.mirrored),
                )
            } else {
                casters.map_or_else(
                    || {
                        pipelines.get(
                            batch.double_sided,
                            self.skin_mirrored(route.base_batch, batch.mirrored),
                        )
                    },
                    |c| {
                        c.shadow_pipeline(
                            masked,
                            batch.double_sided,
                            self.skin_mirrored(route.base_batch, batch.mirrored),
                        )
                    },
                )
            };
            let changed = bindings.pipeline(&mut pass, pipeline, &mut work);
            // 仅同一管线、同一视图、同一风配方可沿用该组。材质及可见实例地址仍逐批处理。
            if changed || wind != batch.wind_recipe {
                work.resource_bind_calls += self.bind_wind_scene(
                    &mut pass,
                    uploads,
                    batch.wind_recipe,
                    family.representative_view,
                    true,
                );
                wind = batch.wind_recipe;
            }
            if changed && self.config.uses_shadow_cascades() {
                // Mask→Opaque移除G1后DX12根位置变化；必须在实际PSO下重绑G2。
                // BG与paired owner继续复用，只重发同一行的动态偏移。
                self.pipelines.bind_shadow_slice(
                    &mut pass,
                    &self.shadow_families,
                    layer.key(),
                    uploads,
                );
                work.resource_bind_calls += 1;
            }
            #[cfg(test)]
            eprintln!("实际Shadow bin={physical_bin} PSO设置完成 masked={masked}");
            if masked {
                pass.set_bind_group(
                    1,
                    self.materials
                        .as_ref()
                        .expect("材质已预检")
                        .bind_group_with_resources(&batch.material_key, uploads),
                    &[],
                );
                work.resource_bind_calls += 1;
            }
            bindings.geometry(self, geometry.page, &mut pass, uploads, &mut work);
            if let Some(casters) = casters {
                let count = route.bins.end - route.bins.start;
                if count == 1 {
                    casters.draw(&mut pass, layer.key(), physical_bin, uploads);
                } else {
                    casters.draw_range(&mut pass, layer.key(), route.bins, uploads);
                }
                // GPU生成实际caster数量；只记录真实间接API，不把候选数当线段/实例。
                work.indirect_indexed(count);
            } else {
                pass.draw_indexed(geometry.triangles.clone(), 0, batch.instances.clone());
                work.indexed(
                    geometry.triangles.end - geometry.triangles.start,
                    batch.instances.end - batch.instances.start,
                    false,
                );
            }
            #[cfg(test)]
            eprintln!("实际Shadow bin={physical_bin} draw编码完成");
        }
        #[cfg(test)]
        eprintln!("实际Shadow layer编码完成：{:?}", layer.key());
        work
    }
}
