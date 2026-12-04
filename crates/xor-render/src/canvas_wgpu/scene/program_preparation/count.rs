//! 原Count候选准备独立装配，不增加每帧动态程序或另一个预算。
use super::super::SceneRenderer;
impl SceneRenderer {
    pub(super) fn stage_count_program(&self) -> super::super::draw_count::DrawCountProgramCache {
        let mut candidate = self
            .draw_count_program_cache
            .as_ref()
            .expect("Count能力与同Context cache已获准")
            .clone();
        candidate.get_or_create();
        candidate
    }
}
