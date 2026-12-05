//! CAD表面来源实例优先重放；排除工具来源但不改变A/B/A覆盖次序。
use super::{super::SceneRenderer, draw::eligible, programs::SurfaceProducerProgram};
use crate::{
    canvas_scene::CanvasDisplayStyle, canvas_wgpu::uploads::FrameUploads,
    production::RenderWorkStats,
};

impl SceneRenderer {
    pub(super) fn draw_ordered_surface_outputs<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        uploads: &mut FrameUploads<'_>,
        style: CanvasDisplayStyle,
        program: &'a SurfaceProducerProgram,
        view_slot: u32,
        projection: [[f32; 4]; 4],
    ) -> RenderWorkStats {
        let mut work = RenderWorkStats::default();
        let materials = self.materials.as_ref().expect("同版实际材质库");
        let clip = super::super::mesh::patch_bounds::ClipContext::new(projection);
        for source in &self.mesh.edge_batches {
            let base = source.batch;
            if !clip.visible(&self.mesh, base) {
                continue;
            }
            let batch = &self.mesh.batches[base];
            if batch.hlod_proxy || !eligible(batch, style) || batch.indices.is_empty() {
                continue;
            }
            let raster = crate::canvas_wgpu::scene::pipeline::raster::slot(
                batch.double_sided,
                self.skin_mirrored(base, batch.mirrored),
            );
            let fragments = self.mesh.base_fragments[base].clone();
            let single = fragments.end - fragments.start == 1;
            let grouped = single.then(|| source.instances.clone()).into_iter();
            let individual = (!single)
                .then(|| source.instances.clone())
                .into_iter()
                .flatten()
                .map(|i| i..i + 1);
            for instances in grouped.chain(individual) {
                for bin in fragments.clone() {
                    let geometry = &self.mesh.base_bins[bin as usize].geometry;
                    if geometry.triangles.is_empty() {
                        continue;
                    }
                    let dynamic = program.outputs.motion_vectors
                        && self.geometry_pages.has_skin_page(geometry.page.0 as usize);
                    let actual = if dynamic {
                        self.surface_outputs.dynamic_program(
                            program.outputs,
                            self.targets
                                .as_ref()
                                .unwrap()
                                .auxiliary
                                .as_ref()
                                .unwrap()
                                .views()
                                .predicted_previous_depth_source
                                .is_some(),
                        )
                    } else {
                        program
                    };
                    let actual = if batch.wind_recipe.is_some() {
                        self.surface_outputs.wind_program(
                            program.outputs,
                            self.targets
                                .as_ref()
                                .unwrap()
                                .auxiliary
                                .as_ref()
                                .unwrap()
                                .views()
                                .predicted_previous_depth_source
                                .is_some(),
                            dynamic,
                        )
                    } else {
                        actual
                    };
                    work.resource_bind_calls +=
                        self.bind_wind_scene(pass, uploads, batch.wind_recipe, view_slot, false);
                    actual.retain_author(&batch.material_key, raster, uploads);
                    pass.set_pipeline(actual.get_for_material(
                        false,
                        batch.double_sided,
                        self.skin_mirrored(base, batch.mirrored),
                        &batch.material_key,
                    ));
                    pass.set_bind_group(
                        1,
                        if actual.retains_program(&batch.material_key, raster)
                            && batch.material_key.control_key().is_none()
                        {
                            super::import_resources::bind_group(
                                materials,
                                &batch.material_key,
                                uploads,
                                super::import_resources::family(&batch.material_key),
                            )
                        } else if actual.retains_program(&batch.material_key, raster)
                            && batch.material_key.control_key().is_some()
                        {
                            materials
                                .control_bind_group_with_resources(&batch.material_key, uploads)
                        } else {
                            materials.bind_group_with_resources(&batch.material_key, uploads)
                        },
                        &[],
                    );
                    work.pipeline_bind_calls += 1;
                    work.resource_bind_calls += 1;
                    if dynamic {
                        self.bind_skin_previous(geometry.page.0 as usize, pass, uploads);
                    }
                    if program.outputs.object_id && !self.pipelines.storage_instances {
                        self.surface_identity.as_ref().unwrap().bind_slot(
                            pass,
                            uploads,
                            if dynamic { 3 } else { 2 },
                        );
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
