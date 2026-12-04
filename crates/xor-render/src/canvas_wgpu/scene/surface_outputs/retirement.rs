//! 删除只撤缓存可见引用；所有已编码Frame仍沿原Owner强引用保活票据。
use super::{programs::SurfaceProducerProgram, SurfaceOutputState};
use crate::canvas_wgpu::scene::material_programs::AuthorProgramDirectory;
use std::sync::Arc;
fn prune(value: &mut Arc<SurfaceProducerProgram>, directory: Option<&AuthorProgramDirectory>) {
    let contains = |digest: &[u8; 32]| directory.is_some_and(|d| d.get(digest).is_some());
    if value.specialized.keys().all(|key| contains(&key.0))
        && value.passthrough.iter().all(contains)
    {
        return;
    }
    let mut next = (**value).clone();
    next.specialized.retain(|key, _| contains(&key.0));
    next.passthrough.retain(contains);
    if next.specialized.is_empty() && next.passthrough.is_empty() {
        next.author_demand = None;
    }
    *value = Arc::new(next);
}
impl SurfaceOutputState {
    pub(in crate::canvas_wgpu::scene) fn retain_author_programs(
        &mut self,
        directory: Option<&AuthorProgramDirectory>,
    ) {
        for producer in self
            .author_producers
            .iter_mut()
            .chain(&mut self.author_dynamic_producers)
            .chain(&mut self.wind_author_producers)
            .flatten()
        {
            prune(producer, directory);
        }
        for program in self.programs.iter_mut().flatten() {
            prune(&mut program.producer, directory);
        }
    }
}
