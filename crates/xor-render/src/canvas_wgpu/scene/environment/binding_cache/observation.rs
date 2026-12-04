//! 仅测试读取真实BG相等关系与参数；不克隆GPU句柄、不创造未计费owner。
use super::{super::state::EnvironmentState, CookBindingReuse};
use crate::canvas_wgpu::CanvasRenderError;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub(in crate::canvas_wgpu) struct CookBindingSnapshot {
    pub reuse: bool,
    pub created_groups: u32,
    pub recipe_count: u32,
    pub aliases: Vec<u32>,
    pub offsets: Vec<u32>,
    pub parameter_bytes: Vec<Vec<u8>>,
}

impl EnvironmentState {
    /// 只读实际state/active/candidate版本选择；参数COW必须沿用原版本选择。
    pub(in crate::canvas_wgpu::scene) fn test_cook_binding_modes(
        &self,
    ) -> (bool, Option<bool>, Option<bool>) {
        let selected = |mode| mode == CookBindingReuse::PerScratch;
        (
            selected(self.binding_reuse),
            self.hdr
                .as_ref()
                .map(|current| selected(current.version.binding_reuse)),
            self.stream
                .candidate
                .as_ref()
                .map(|candidate| selected(candidate.current.version.binding_reuse)),
        )
    }

    /// 控件仅用于独立候选；无资源/预留fresh状态设置一次后，重载/恢复也不改模式。
    pub(in crate::canvas_wgpu::scene) fn test_force_cook_binding_reuse(
        &mut self,
        reuse: bool,
    ) -> Result<(), CanvasRenderError> {
        if self.binding_force_locked
            || self.bank.is_some()
            || self.hdr.is_some()
            || self.stream.candidate.is_some()
            || self.dfg.is_some()
            || self.pipelines.is_some()
            || self.scheduled_cook.is_some()
            || self.version_id != 0
            || self.next_version != 1
            || self.budget.used_bytes() != 0
        {
            return Err(CanvasRenderError::InvalidEnvironment {
                reason: "Cook绑定候选只能在无资源和预留的fresh状态设置一次",
            });
        }
        self.binding_reuse = CookBindingReuse::from_reuse(reuse);
        self.binding_force_locked = true;
        Ok(())
    }

    pub(in crate::canvas_wgpu::scene) fn test_cook_binding_snapshot(
        &self,
    ) -> Option<CookBindingSnapshot> {
        let scratch = self
            .scheduled_cook
            .as_deref()
            .or_else(|| self.stream.candidate.as_ref()?.current.scratch.as_deref())
            .or_else(|| self.hdr.as_ref()?.scratch.as_deref())?;
        let mut unique = Vec::<&wgpu::BindGroup>::new();
        let mut aliases = Vec::with_capacity(scratch.bound_recipes.len());
        for bound in &scratch.bound_recipes {
            let alias =
                if let Some(index) = unique.iter().position(|group| **group == bound.bind_group) {
                    index
                } else {
                    unique.push(&bound.bind_group);
                    unique.len() - 1
                };
            aliases.push(alias as u32);
        }
        Some(CookBindingSnapshot {
            reuse: scratch.binding_creation.mode == CookBindingReuse::PerScratch,
            created_groups: scratch.binding_creation.created_groups,
            recipe_count: scratch.bound_recipes.len() as u32,
            aliases,
            offsets: scratch
                .bound_recipes
                .iter()
                .map(|b| b.parameter_offset)
                .collect(),
            parameter_bytes: scratch
                .bound_recipes
                .iter()
                .map(|b| bytemuck::bytes_of(&b.recipe.params).to_vec())
                .collect(),
        })
    }
}
