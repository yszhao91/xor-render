//! 每个真实作者程序owner独立票据；联合预算先含全部候选与旧读者。
use super::super::{SceneRenderer, material_programs::ProgramCapacityLease};
use crate::canvas_wgpu::CanvasRenderError;
pub(super) struct AuthorCapacities {
    pub main: Option<ProgramCapacityLease>,
    pub probe: Option<ProgramCapacityLease>,
    pub surface: Option<ProgramCapacityLease>,
    pub dynamic: Option<ProgramCapacityLease>,
    pub wind: [Option<ProgramCapacityLease>; 2],
}
impl AuthorCapacities {
    pub(super) fn reserve(
        r: &SceneRenderer,
        other: u32,
        counts: [u32; 6],
    ) -> Result<Self, CanvasRenderError> {
        let mut tickets = Vec::with_capacity(6);
        for count in counts {
            tickets.push(if count == 0 {
                None
            } else {
                Some(r.pipelines.author_programs.counter.reserve(
                    other,
                    count,
                    r.config.scene_optional_pipeline_limit,
                )?)
            });
        }
        let mut t = tickets.into_iter();
        Ok(Self {
            main: t.next().unwrap(),
            probe: t.next().unwrap(),
            surface: t.next().unwrap(),
            dynamic: t.next().unwrap(),
            wind: [t.next().unwrap(), t.next().unwrap()],
        })
    }
}
