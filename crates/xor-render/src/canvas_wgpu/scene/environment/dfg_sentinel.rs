//! 仅测试的提交边界桥；使用原生产PSO/Recipe，不写替代DFG算法。
use super::{
    binding::{EnvironmentBufferBinding, EnvironmentTextureBinding},
    pipeline::CookPipelines,
    recipes::Recipe,
};
use crate::canvas_wgpu::resource_budget::ResourceBudget;

mod encoding;
mod plan;
pub(in crate::canvas_wgpu::scene) use plan::DfgSentinelRecipe;

/// 独立诊断只实际分配原DFG目标与完整参数slab；不代表完整Canvas环境版本。
pub(in crate::canvas_wgpu::scene) struct DfgSubmissionSentinel {
    pipelines: CookPipelines,
    output: EnvironmentTextureBinding,
    slab: EnvironmentBufferBinding,
    bound: Vec<SentinelRecipe>,
    budget: ResourceBudget,
}

struct SentinelRecipe {
    original_index: usize,
    recipe: Recipe,
    bind_group: wgpu::BindGroup,
    parameter_offset: u32,
}

impl DfgSubmissionSentinel {
    /// observer的Texture/View克隆始终携同真实分配凭证。
    pub(in crate::canvas_wgpu::scene) fn output(&self) -> EnvironmentTextureBinding {
        self.output.clone()
    }

    pub(in crate::canvas_wgpu::scene) fn budget(&self) -> ResourceBudget {
        self.budget.clone()
    }

    pub(in crate::canvas_wgpu::scene) fn recipe_snapshot(&self) -> Vec<DfgSentinelRecipe> {
        self.bound
            .iter()
            .map(|bound| DfgSentinelRecipe {
                original_index: bound.original_index,
                parameter_offset: bound.parameter_offset,
                parameter_bytes: bytemuck::bytes_of(&bound.recipe.params).to_vec(),
                extent_face_mip: bound.recipe.params.extent_face_mip,
                counts_origin: bound.recipe.params.counts_origin,
                groups: bound.recipe.groups,
                evaluations: bound.recipe.evaluations,
            })
            .collect()
    }
}
