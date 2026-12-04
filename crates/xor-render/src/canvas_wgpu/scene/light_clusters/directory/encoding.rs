//! 每次真实Render独立重建；Count/Scan/Scatter必须由实际帧图先于唯一HDR消费。
use super::{DirectoryLayout, DirectoryProgram, DirectoryResources};
use crate::production::RenderWorkStats;

#[derive(Clone, Copy)]
pub(in crate::canvas_wgpu::scene) enum DirectoryStage {
    Count,
    Scan,
    Scatter,
}

impl DirectoryProgram {
    pub fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        resources: &DirectoryResources,
        layout: DirectoryLayout,
        stage: DirectoryStage,
    ) -> RenderWorkStats {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Xor bounded XYZ nonempty-word directory"),
            timestamp_writes: None,
        });
        let mut stats = RenderWorkStats::default();
        let mut dispatch = |pipeline: &wgpu::ComputePipeline, row: usize, groups: [u32; 2]| {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(
                0,
                &resources.binding,
                &[(row as u32) * layout.uniform_stride],
            );
            pass.dispatch_workgroups(groups[0], groups[1], 1);
            stats.compute_dispatches += 1;
            stats.pipeline_bind_calls += 1;
            stats.resource_bind_calls += 1;
        };
        match stage {
            DirectoryStage::Count => dispatch(&self.count, 0, layout.dispatch),
            DirectoryStage::Scatter => dispatch(&self.scatter, 0, layout.dispatch),
            DirectoryStage::Scan => {
                for index in 0..layout.level_count {
                    dispatch(&self.scan, 1 + index, layout.levels[index].dispatch);
                }
                for index in (0..layout.level_count - 1).rev() {
                    let row = layout.level_count + (layout.level_count - 1 - index);
                    dispatch(&self.carry, row, layout.levels[index].dispatch);
                }
            }
        }
        stats
    }
}
