//! CAD来源实例优先的表面提交；分页不能把覆盖顺序变成页优先。
use super::{SceneRenderer, materials::MaterialGpuCache};
use crate::{
    canvas_scene::CanvasDisplayStyle,
    canvas_wgpu::uploads::FrameUploads,
    production::{RenderAlphaMode, RenderWorkStats},
};

impl SceneRenderer {
    pub(super) fn draw_ordered_surfaces<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        materials: &'a MaterialGpuCache,
        uploads: &mut FrameUploads<'_>,
        style: CanvasDisplayStyle,
        slot: u32,
        projection: [[f32; 4]; 4],
    ) -> RenderWorkStats {
        let mut work = RenderWorkStats::default();
        let ordinary = self
            .mesh
            .edge_batches
            .iter()
            .map(|source| (source.batch, source.instances.clone()));
        // 轴向Gizmo没有边线目录，仍在所有原对象之后按既有追加顺序绘制。
        let gizmos = self
            .mesh
            .batches
            .iter()
            .enumerate()
            .filter(|(_, batch)| batch.draw_domain == super::mesh::SceneDrawDomain::EditorOverlay)
            .map(|(base, batch)| (base, batch.instances.clone()));
        let clip = super::mesh::patch_bounds::ClipContext::new(projection);
        for (base, source_instances) in ordinary.chain(gizmos) {
            if !clip.visible(&self.mesh, base) {
                continue;
            }
            let batch = &self.mesh.batches[base];
            if batch.draw_domain == super::mesh::SceneDrawDomain::VisualFeedback
                || batch.hlod_proxy
                || batch.material.surface.alpha_mode == RenderAlphaMode::Blend
                || (style == CanvasDisplayStyle::Wireframe && !batch.always_shaded)
                || batch.indices.is_empty()
            {
                continue;
            }
            let raster = super::pipeline::raster::slot(
                batch.double_sided,
                self.skin_mirrored(base, batch.mirrored),
            );
            let contour = if style == CanvasDisplayStyle::ShadedEdges
                && self.base_contour_material(&batch.material_key)
            {
                batch.primitive.contour_mask()
            } else {
                None
            };
            let pipeline = if let Some(mask) = contour {
                self.pipelines.contours.get(
                    mask,
                    batch.double_sided,
                    self.skin_mirrored(base, batch.mirrored),
                    self.environment.mode(),
                )
            } else {
                self.main_surface_for(
                    &batch.material_key,
                    crate::canvas::RenderCanvasProfile::Cad,
                    false,
                    false,
                    raster,
                )
                .get(
                    batch.double_sided,
                    self.skin_mirrored(base, batch.mirrored),
                    self.environment.mode(),
                )
            };
            pass.set_pipeline(pipeline);
            self.bind_main_material(
                pass,
                materials,
                uploads,
                &batch.material_key,
                batch.wind_recipe,
                slot,
                crate::canvas::RenderCanvasProfile::Cad,
                false,
                (raster, super::material_programs::AuthorRasterRole::Direct),
            );
            work.pipeline_bind_calls += 1;
            work.resource_bind_calls += 2 + u32::from(!self.mesh.wind_recipes.is_empty());
            let fragments = self.mesh.base_fragments[base].clone();
            let single = fragments.end - fragments.start == 1;
            let grouped = single.then(|| source_instances.clone()).into_iter();
            let individual = (!single)
                .then(|| source_instances.clone())
                .into_iter()
                .flatten()
                .map(|instance| instance..instance + 1);
            // 单片段保持ISM；跨页则来源实例优先，消费完其全部片段再换对象。
            for instances in grouped.chain(individual) {
                for bin in fragments.clone() {
                    let geometry = &self.mesh.base_bins[bin as usize].geometry;
                    if geometry.triangles.is_empty() {
                        continue;
                    }
                    self.geometry_pages.bind(geometry.page, pass, uploads);
                    pass.draw_indexed(geometry.triangles.clone(), 0, instances.clone());
                    work.geometry_page_bind_calls += 1;
                    work.indexed(
                        geometry.triangles.end - geometry.triangles.start,
                        instances.end - instances.start,
                        false,
                    );
                }
            }
        }
        work
    }
}
