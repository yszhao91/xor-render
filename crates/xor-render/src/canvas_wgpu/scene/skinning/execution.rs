//! 原图实际Compute写唯一VB；读者票据由编码完成守卫持有，取消不会发布ready。
use crate::{
    canvas_wgpu::{scene::SceneRenderer, uploads::FrameUploads},
    production::RenderWorkStats,
};
impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn encode_skinning(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
    ) -> RenderWorkStats {
        let Some(work) = self.skinning.pending.take() else {
            return Default::default();
        };
        let program = self
            .skinning
            .program
            .as_ref()
            .expect("蒙皮实际PSO已经联合准入");
        let mut stats = RenderWorkStats::default();
        for (slot, seed) in &work.seeds {
            let page = work.resources.pages[*slot].as_ref().unwrap();
            let (rest, rest_lease) = self.geometry_pages.skin_rest(*slot);
            uploads.retain_frame_resource(rest_lease.clone());
            let vertices = seed.as_ref().map_or(rest, |p| &p.vertices.buffer);
            encoder.copy_buffer_to_buffer(
                vertices,
                0,
                &page.vertices.buffer,
                0,
                u64::from(page.vertex_count) * 72,
            );
            stats.buffer_copy_commands += 1;
            stats.buffer_copy_bytes += u64::from(page.vertex_count) * 72;
            if let Some(seed) = seed {
                encoder.copy_buffer_to_buffer(
                    &seed.positions.buffer,
                    0,
                    &page.positions.buffer,
                    0,
                    u64::from(page.vertex_count) * 16,
                );
                stats.buffer_copy_commands += 1;
                stats.buffer_copy_bytes += u64::from(page.vertex_count) * 16;
            }
        }
        for (slot, params, groups) in &work.initializers {
            let job = work
                .jobs
                .iter()
                .find(|j| j.page == *slot)
                .expect("初始化实际页有影响行");
            let page = work.resources.pages[*slot].as_ref().unwrap();
            let (rest, lease) = self.geometry_pages.skin_rest(*slot);
            uploads.retain_frame_resource(lease.clone());
            program.dispatch(
                device,
                encoder,
                [
                    rest,
                    &job.influences.buffer,
                    &job.palette.buffer,
                    &page.vertices.buffer,
                    &page.positions.buffer,
                    &params.buffer,
                    job.morph
                        .as_ref()
                        .map_or(&job.influences.buffer, |b| &b.buffer),
                ],
                *groups,
            );
            stats.compute_dispatches += 1;
            stats.pipeline_bind_calls += 1;
            stats.resource_bind_calls += 1;
        }
        for job in &work.jobs {
            let page = work.resources.pages[job.page].as_ref().unwrap();
            let (rest, lease) = self.geometry_pages.skin_rest(job.page);
            uploads.retain_frame_resource(lease.clone());
            program.dispatch(
                device,
                encoder,
                [
                    rest,
                    &job.influences.buffer,
                    &job.palette.buffer,
                    &page.vertices.buffer,
                    &page.positions.buffer,
                    &job.params.buffer,
                    job.morph
                        .as_ref()
                        .map_or(&job.influences.buffer, |b| &b.buffer),
                ],
                job.groups,
            );
            stats.compute_dispatches += 1;
            stats.pipeline_bind_calls += 1;
            stats.resource_bind_calls += 1;
        }
        work.resources
            .encoded
            .store(true, std::sync::atomic::Ordering::Release);

        // 租约不能只留裸Buffer；被丢弃的命令同样释放整份闭合work。
        xor_gpu::on_encoder_work_done(encoder, move || drop(work));
        stats
    }
}
