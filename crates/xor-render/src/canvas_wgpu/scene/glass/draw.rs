//! 有界玻璃来源子集保持alpha/Mask、源对象、裁剪view与实际物理页身份。
use super::super::{post_pipeline::set_viewport, targets::FrameTargets, SceneRenderer};
use crate::{
    canvas::RenderCanvasProfile,
    canvas_scene::CanvasDisplayStyle,
    canvas_wgpu::{uploads::FrameUploads, views::FrameViewsPlan},
    production::{RenderAlphaMode, RenderWorkStats},
};
impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn draw_glass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        targets: &FrameTargets,
        views: &FrameViewsPlan,
        display_style: CanvasDisplayStyle,
        coverage: bool,
    ) -> RenderWorkStats {
        let mut work = RenderWorkStats::default();
        if !self.glass.active {
            return work;
        }
        let materials = self.materials.as_ref().unwrap();
        let mut pass = load_pass(
            encoder,
            targets,
            if coverage {
                "Xor existing HDR coverage Blend"
            } else {
                "Xor single layer HDR transmission"
            },
        );
        for view in views.views() {
            let style = if view.profile == RenderCanvasProfile::Game {
                CanvasDisplayStyle::Shaded
            } else {
                display_style
            };
            set_viewport(&mut pass, view.rect);
            let slot = view.output_slot as usize;
            pass.set_bind_group(
                0,
                self.light_binding(slot).gpu(),
                &[self.view_uniforms.offset(view.output_slot)],
            );
            self.light_binding(slot).retain_resources(uploads);
            self.retain_lighting_for_view(view.output_slot, uploads);
            pass.set_bind_group(
                2,
                self.lighting_bindings_for_view(view.output_slot),
                self.lighting_dynamic_offsets_for_view(view.output_slot),
            );
            self.bind_instance_attributes(&mut pass, uploads);
            work.resource_bind_calls += 2;
            if coverage {
                let draws = super::super::mesh::transparent::ordered_for_view(
                    &self.mesh,
                    &view.camera,
                    view.visibility_distance,
                );
                work += self.draw_transparent(
                    &mut pass,
                    materials,
                    uploads,
                    &draws,
                    style,
                    view.profile,
                    view.output_slot,
                );
                continue;
            }
            let row = self
                .glass
                .views
                .iter()
                .position(|v| v.slot == view.output_slot)
                .unwrap();
            let v = &self.glass.views[row];
            let u = self.glass.uniforms.as_ref().unwrap();
            let d = self.glass.metric.as_ref().unwrap();
            uploads.retain_frame_resource(u.lease.clone());
            uploads.retain_frame_resource(d.lease.clone());
            for l in &v.background.leases {
                uploads.retain_frame_resource(l.clone());
            }
            let draws = super::super::mesh::transparent::ordered_glass_for_view(
                &self.mesh,
                &view.camera,
                view.visibility_distance,
            );
            for draw in draws {
                let batch = &self.mesh.batches[draw.batch];
                if !batch.draw_domain.visible_in(view.profile)
                    || (style == CanvasDisplayStyle::Wireframe && !batch.always_shaded)
                {
                    continue;
                }
                let family = usize::from(batch.material_key.coated())
                    + 2 * usize::from(batch.material_key.specular_textured());
                let blend = batch.material.surface.alpha_mode == RenderAlphaMode::Blend;
                let raster = super::super::pipeline::raster::slot(
                    batch.double_sided,
                    self.skin_mirrored(draw.batch, batch.mirrored),
                );
                let pipeline = if blend {
                    self.main_transparent_for(&batch.material_key, view.profile, true, raster)
                        .get(
                            batch.double_sided,
                            self.skin_mirrored(draw.batch, batch.mirrored),
                            self.environment.mode(),
                        )
                } else {
                    self.main_surface_for(&batch.material_key, view.profile, false, true, raster)
                        .get(
                            batch.double_sided,
                            self.skin_mirrored(draw.batch, batch.mirrored),
                            self.environment.mode(),
                        )
                };
                pass.set_pipeline(pipeline);
                self.bind_main_material(
                    &mut pass,
                    materials,
                    uploads,
                    &batch.material_key,
                    batch.wind_recipe,
                    view.output_slot,
                    view.profile,
                    true,
                    (
                        raster,
                        if blend {
                            super::super::material_programs::AuthorRasterRole::Transparent
                        } else {
                            super::super::material_programs::AuthorRasterRole::Direct
                        },
                    ),
                );
                let metric = self.glass.rows[&(draw.batch, draw.instance)];
                pass.set_bind_group(
                    3,
                    v.bindings[family].as_ref().unwrap(),
                    &[
                        (row as u64 * u.stride) as u32,
                        (u64::from(metric) * d.stride) as u32,
                    ],
                );
                for bin in self.mesh.base_fragments[draw.batch].clone() {
                    let geometry = &self.mesh.base_bins[bin as usize].geometry;
                    if geometry.triangles.is_empty() {
                        continue;
                    }
                    self.geometry_pages.bind(geometry.page, &mut pass, uploads);
                    pass.draw_indexed(
                        geometry.triangles.clone(),
                        0,
                        draw.instance..draw.instance + 1,
                    );
                    work.geometry_page_bind_calls += 1;
                    work.indexed(geometry.triangles.end - geometry.triangles.start, 1, false);
                }
                work.pipeline_bind_calls += 1;
                work.resource_bind_calls += 3 + u32::from(!self.mesh.wind_recipes.is_empty());
            }
        }
        work
    }
}
fn load_pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    t: &FrameTargets,
    label: &str,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: t.hdr_attachment(),
            resolve_target: t.hdr_resolve_target(),
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: &t.depth,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}
