//! 每个真实数组层清1/LessEqual并读取E79同版形变VB；Mask仍走原材质覆盖。
use super::super::{
    shadow_cascades::ShadowSliceKey, shadow_draw_routes::ShadowDrawRoutes, SceneRenderer,
};
use crate::{
    canvas_wgpu::uploads::FrameUploads,
    production::{RenderAlphaMode, RenderWorkStats},
};
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn draw_local_shadows(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
    ) -> RenderWorkStats {
        let state = &self.local_shadows;
        if !state.active {
            return Default::default();
        }
        let owner = state.owner.as_ref().expect("同获准array owner");
        let program = state.program.as_ref().expect("同获准Raster程序");
        for lease in &owner.leases {
            uploads.retain_frame_resource(lease.clone());
        }
        let mut total = RenderWorkStats::default();
        for (face, layer) in owner.layers.iter().enumerate() {
            let camera_mask = state.geometry.faces[face].masks[0];
            let view_slot = state
                .geometry
                .view_masks
                .iter()
                .position(|m| *m == Some(camera_mask))
                .expect("当前face同camera family") as u32;
            let key = ShadowSliceKey {
                family_slot: face as u32,
                cascade_index: 0,
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Xor Point/Spot standard depth face"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: layer,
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
            if self.mesh.indices.is_empty() {
                continue;
            }
            self.uniform_bind_group.retain_resources(uploads);
            pass.set_bind_group(
                0,
                self.uniform_bind_group.gpu(),
                &[self.view_uniforms.offset(view_slot)],
            );
            self.bind_instance_attributes(&mut pass, uploads);
            total.resource_bind_calls += 1;
            let grouped =
                state.casters.is_some() && self.indirect_index_mode.global_first_instance();
            // 每个局部灯面有独立深度附件、相机和偏移。缓存不得跨面或跨帧复用。
            let mut bindings = super::super::draw_routes::RasterBindings::depth(self);
            let mut wind = None;
            for route in ShadowDrawRoutes::for_light(
                &self.mesh,
                grouped,
                Some(state.geometry.faces[face].matrix),
            ) {
                let physical_bin = route.bins.start as usize;
                let batch = &self.mesh.batches[route.base_batch];
                let geometry = route.geometry;
                let packed = bindings.caster(self, geometry.page, batch.opaque_wind_depth());
                let masked = batch.material.surface.alpha_mode == RenderAlphaMode::Mask;
                let mirrored = self.skin_mirrored(route.base_batch, batch.mirrored);
                let author = masked
                    .then(|| {
                        self.author_mask_shadow_pipeline(
                            batch,
                            state.casters.is_some(),
                            true,
                            mirrored,
                            uploads,
                        )
                    })
                    .flatten();
                let pipeline = if let Some(author) = author {
                    author
                } else if batch.wind_recipe.is_some() {
                    self.wind_shadow_pipeline(
                        masked,
                        packed,
                        state.casters.is_some(),
                        true,
                        batch.double_sided,
                        mirrored,
                    )
                } else {
                    state.casters.as_ref().map_or_else(
                        || program.direct[usize::from(masked)].get(batch.double_sided, mirrored),
                        |c| c.shadow_pipeline(masked, batch.double_sided, mirrored),
                    )
                };
                let changed = bindings.pipeline(&mut pass, pipeline, &mut total);
                if changed || wind != batch.wind_recipe {
                    total.resource_bind_calls += self.bind_wind_scene(
                        &mut pass,
                        uploads,
                        batch.wind_recipe,
                        view_slot,
                        true,
                    );
                    wind = batch.wind_recipe;
                }
                // G2 的偏移在当前面固定。PSO 切换后仍须重绑 DX12 的私有根位置。
                if changed {
                    pass.set_bind_group(
                        2,
                        &owner.raster_binding,
                        &[(face as u64 * owner.raster_stride) as u32],
                    );
                    total.resource_bind_calls += 1;
                }
                if masked {
                    pass.set_bind_group(
                        1,
                        self.materials
                            .as_ref()
                            .expect("Mask材质已准入")
                            .bind_group_with_resources(&batch.material_key, uploads),
                        &[],
                    );
                    total.resource_bind_calls += 1;
                }
                bindings.geometry(self, geometry.page, &mut pass, uploads, &mut total);
                if let Some(c) = &state.casters {
                    let count = route.bins.end - route.bins.start;
                    if count == 1 {
                        c.draw(&mut pass, key, physical_bin, uploads);
                    } else {
                        c.draw_range(&mut pass, key, route.bins, uploads);
                    }
                    // 间接参数未回读，候选数量不能冒充实际实例/三角形或线段。
                    total.indirect_indexed(count);
                } else {
                    pass.draw_indexed(geometry.triangles.clone(), 0, batch.instances.clone());
                    total.indexed(
                        geometry.triangles.end - geometry.triangles.start,
                        batch.instances.end - batch.instances.start,
                        false,
                    );
                }
            }
        }
        total
    }
}
