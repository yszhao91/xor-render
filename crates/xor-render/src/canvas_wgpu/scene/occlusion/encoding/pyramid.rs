//! 每recipe真实单mip作用域；当前实现分Pass，之后合并须独立证据与测量。
use super::PyramidTimestamps;
use crate::canvas_wgpu::{
    scene::occlusion::{pipeline::ProducerPipelines, resources::PyramidResources},
    uploads::FrameUploads,
};

pub(super) fn encode(
    encoder: &mut wgpu::CommandEncoder,
    uploads: &mut FrameUploads<'_>,
    pipelines: &ProducerPipelines,
    view: &PyramidResources,
    timestamps: Option<PyramidTimestamps<'_>>,
) {
    view.retain(uploads);
    let count = view.recipes.recipes.len();
    for (index, recipe) in view.recipes.recipes.iter().enumerate() {
        let writes = timestamps.as_ref().and_then(|t| {
            (index == 0 || index + 1 == count).then_some(wgpu::ComputePassTimestampWrites {
                query_set: t.query_set,
                beginning_of_pass_write_index: (index == 0).then_some(t.beginning),
                end_of_pass_write_index: (index + 1 == count).then_some(t.end),
            })
        });
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("HZB actual Reverse-Z mip min"),
            timestamp_writes: writes,
        });
        pass.set_pipeline(if recipe.level == 0 {
            &pipelines.base
        } else {
            &pipelines.reduce
        });
        pass.set_bind_group(0, &view.groups[recipe.level as usize], &[recipe.offset]);
        pass.dispatch_workgroups(recipe.groups[0], recipe.groups[1], 1);
    }
}
