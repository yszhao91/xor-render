//! 页/材质/PSO已由外层run固定；这里只消费实际Count或同序原Args尾singleton。
use super::{DrawCountRoute, GpuDrawCount};
use crate::canvas_wgpu::uploads::FrameUploads;
use crate::production::RenderWorkStats;

impl GpuDrawCount {
    /// caller只绑一次原G3 visible/zeroBase；分chunk不会伪报重复资源绑定。
    pub(in crate::canvas_wgpu::scene) fn draw_run(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        view: usize,
        route: DrawCountRoute,
        originalrun_index: usize,
        uploads: &mut FrameUploads<'_>,
    ) -> RenderWorkStats {
        assert!(view < 16);
        let mut work = RenderWorkStats::default();
        for chunk in self.catalog.chunks(route, originalrun_index) {
            if let Some(run) = chunk.packed_run {
                let row = self.catalog.runs[run as usize];
                let maximum = row[1] - row[0];
                let offset =
                    (view as u64 * u64::from(self.catalog.command_count) + u64::from(row[0])) * 20;
                let count_offset =
                    (view as u64 * u64::from(self.catalog.run_count) + u64::from(run)) * 4;
                debug_assert_eq!(offset % 4, 0);
                debug_assert_eq!(count_offset % 4, 0);
                uploads.retain_frame_resource(self.leases[3].clone());
                uploads.retain_frame_resource(self.leases[4].clone());
                pass.multi_draw_indexed_indirect_count(
                    &self.buffers[3],
                    offset,
                    &self.buffers[4],
                    count_offset,
                    maximum,
                );
                work.indirect_indexed_count(maximum);
            } else {
                let edge = u64::from(matches!(route, DrawCountRoute::Edges))
                    * u64::from(self.catalog.bin_count);
                let offset = (view as u64 * u64::from(self.catalog.bin_count) * 2
                    + edge
                    + u64::from(chunk.bins.start))
                    * 20;
                uploads.retain_frame_resource(self.source_lease.clone());
                let count = chunk.bins.end - chunk.bins.start;
                if count == 1 {
                    pass.draw_indexed_indirect(&self.source_args, offset);
                } else {
                    pass.multi_draw_indexed_indirect(&self.source_args, offset, count);
                }
                work.indirect_indexed(count);
            }
        }
        // 旧indirect helper隐含G3一次；这里没有set_bind_group，caller按真实调用补一次。
        work.resource_bind_calls = 0;
        work
    }
}
