//! 在已有 HDR pass 的同一深度附件上提前建立遮挡，禁止清深度或重排原材质。
use super::*;
use crate::canvas_wgpu::scene::{draw_routes::RasterBindings, material_programs::AuthorRasterRole};
impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn prime_clusters<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        materials: &'a MaterialGpuCache,
        uploads: &mut FrameUploads<'_>,
        routes: SceneDrawRoutes<'a>,
        view: &FrameView,
        #[cfg(debug_assertions)] mut stats: Option<
            &mut super::super::gpu_timing::raster::RasterStudy,
        >,
    ) -> RenderWorkStats {
        let mut work = RenderWorkStats::default();
        let SceneDrawRoutes::Visible(owner, _) = routes else {
            return work;
        };
        if owner.depth_runs.is_empty() {
            return work;
        }
        let Some(depth) = self.pipelines.cluster_depth() else {
            return work;
        };
        let mut bindings = RasterBindings::default();
        let (_, forward, _) = view.camera.light_depth_camera();
        for run in &owner.depth_runs {
            let bin = &self.mesh.base_bins[run.bin];
            let b = &self.mesh.batches[bin.base_batch as usize];
            let along = run
                .travel
                .iter()
                .zip(forward)
                .map(|(a, b)| a * b)
                .sum::<f32>();
            let distance = run.travel.iter().map(|v| v * v).sum::<f32>();
            // 逆序或混序且沿视线分层才值得二次提交。侧视平铺、已近到远均保持原路径。
            if (!run.mixed && along >= 0.)
                || along * along < 0.36 * distance
                || !b.draw_domain.visible_in(view.profile)
                || self.main_layer_key(&b.material_key, view.profile, false) != 0
                || self.skin_mirrored(bin.base_batch as usize, b.mirrored)
            {
                continue;
            }
            bindings.pipeline(pass, depth, &mut work);
            self.bind_main_material(
                pass,
                materials,
                uploads,
                &b.material_key,
                None,
                view.output_slot,
                view.profile,
                false,
                (0, AuthorRasterRole::Visible),
            );
            bindings.geometry(self, bin.geometry.page, pass, uploads, &mut work);
            #[cfg(debug_assertions)]
            if let Some(query) = stats.as_mut() {
                query.clustered_depth(pass);
            }
            owner.draw_depth_clusters(pass, view.output_slot as usize, run.offset, uploads);
            work.indirect_indexed(32);
            work.resource_bind_calls += 3;
        }
        #[cfg(debug_assertions)]
        if let Some(query) = stats {
            query.close(pass);
        }
        work
    }
}
