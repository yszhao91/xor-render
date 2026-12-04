//! Main与ID复用相同来源次序、分页与实例遍历；不逐帧构造第二份目录。
use super::{GeometryDrawAddress, SceneBatch, SceneMesh};
use std::ops::Range;
impl SceneMesh {
    pub(in crate::canvas_wgpu::scene) fn authored_line_draws(
        &self,
    ) -> impl Iterator<Item = (&SceneBatch, &GeometryDrawAddress, Range<u32>)> {
        self.edge_batches
            .iter()
            .filter(|source| {
                let b = &self.batches[source.batch];
                b.primitive.is_authored_line()
                    && b.draw_domain != super::draw_domain::SceneDrawDomain::VisualFeedback
            })
            .flat_map(move |source| {
                let fragments = self.base_fragments[source.batch].clone();
                let single = fragments.end - fragments.start == 1;
                let grouped = single.then(|| source.instances.clone()).into_iter();
                let individual = (!single)
                    .then(|| source.instances.clone())
                    .into_iter()
                    .flatten()
                    .map(|i| i..i + 1);
                grouped.chain(individual).flat_map(move |instances| {
                    fragments.clone().map(move |bin| {
                        (
                            &self.batches[source.batch],
                            &self.base_bins[bin as usize].geometry,
                            instances.clone(),
                        )
                    })
                })
            })
            .filter(|(_, geometry, _)| !geometry.edges.is_empty())
    }
}
