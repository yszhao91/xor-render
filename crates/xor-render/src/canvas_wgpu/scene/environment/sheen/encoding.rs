//! 每次真实Cook保留源/输出/参数凭证；仅提交完成发布成功，丢命令后仍可重录。
use super::super::state::EnvironmentState;
use super::recipes::SheenRecipeKind;
use crate::canvas_wgpu::uploads::FrameUploads;

#[derive(Clone, Copy, Debug, Default)]
pub(in crate::canvas_wgpu) struct SheenCookExecution {
    pub recipe_count: u32,
    pub pipeline_bind_calls: u32,
    pub evaluation_count: u64,
    pub energy_cooked: bool,
}

impl EnvironmentState {
    pub(in crate::canvas_wgpu::scene) fn encode_sheen_environment(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
    ) -> SheenCookExecution {
        let Some(scheduled) = &self.sheen.scheduled else {
            return self.encode_sheen_energy(encoder, uploads);
        };
        let scratch = &scheduled.scratch;
        for lease in [
            &scratch.source_cube.lease,
            &scratch.version.cube.lease,
            &scratch.version.energy.binding.lease,
            &scratch.slab.lease,
        ] {
            uploads.retain_frame_resource(lease.clone());
        }
        let mut begin = scheduled.range[0];
        let mut pipeline_bind_calls = 0;
        while begin < scheduled.range[1] {
            let kind = scratch.recipes.rows[begin].kind;
            let end = (begin + 1..scheduled.range[1])
                .find(|&i| scratch.recipes.rows[i].kind != kind)
                .unwrap_or(scheduled.range[1]);
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Xor real Charlie environment Cook"),
                timestamp_writes: None,
            });
            pass.set_pipeline(match kind {
                SheenRecipeKind::Cube => &scratch.programs.cube,
                SheenRecipeKind::Energy => &scratch.programs.energy,
            });
            pipeline_bind_calls += 1;
            for i in begin..end {
                pass.set_bind_group(0, &scratch.bound[i].group, &[scratch.bound[i].offset]);
                let [x, y, z] = scratch.recipes.rows[i].groups;
                pass.dispatch_workgroups(x, y, z);
            }
            begin = end;
        }
        let completion = scheduled.token.clone();
        encoder.on_submitted_work_done(move || completion.completed());
        let rows = &scratch.recipes.rows[scheduled.range[0]..scheduled.range[1]];
        SheenCookExecution {
            recipe_count: rows.len() as u32,
            pipeline_bind_calls,
            evaluation_count: rows.iter().map(|r| r.evaluations).sum(),
            energy_cooked: rows.iter().any(|r| r.kind == SheenRecipeKind::Energy),
        }
    }
}
