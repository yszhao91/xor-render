//! Select→最多L轮细化→Seams；每次独立ComputePass barrier后原LOD Cull才读取。
use super::TerrainVisibility;
use crate::{canvas_wgpu::uploads::FrameUploads, production::RenderWorkStats};
impl TerrainVisibility {
    pub(in crate::canvas_wgpu::scene) fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        view: u32,
        stride: u64,
        limit: u32,
    ) -> RenderWorkStats {
        let bindings = self.bindings.as_ref().expect("同view原LOD输入已绑定");
        for lease in bindings.leases.iter() {
            uploads.retain_frame_resource(lease.clone());
        }
        let count = (self.buffers[0].size() / 64) as u32;
        let (x, y) = crate::canvas_wgpu::scene::visibility::dispatch(count, limit);
        let offset = (u64::from(view) * stride) as u32;
        let phases = std::iter::once((0, 0))
            .chain((0..self.maximum_level as usize).map(|round| (1, 1 + round % 2)))
            .chain(std::iter::once((2, 3 + self.maximum_level as usize % 2)));
        for (pipeline, group) in phases {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Xor actual bounded terrain GeoMip phase"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&bindings.program.pipelines[pipeline]);
            pass.set_bind_group(0, &bindings.groups[group], &[offset]);
            pass.dispatch_workgroups(x, y, 1);
        }
        let calls = self.maximum_level + 2;
        RenderWorkStats {
            compute_dispatches: calls,
            pipeline_bind_calls: calls,
            resource_bind_calls: calls,
            ..Default::default()
        }
    }
}
