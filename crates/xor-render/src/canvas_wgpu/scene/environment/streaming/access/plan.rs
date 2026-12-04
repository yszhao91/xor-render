//! 完成前缀与下一连续batch的访问装配。
use super::super::{
    super::{layout::PROJECTION_SIZE, recipes::RecipePlan},
    types::{BatchRange, CandidateProgressSnapshot},
};
use super::{
    coverage::{Builder, invalid},
    types::{AccessRole, BatchAccessPlan, ResourceAccess},
};
use crate::{AccessMode, canvas_wgpu::CanvasRenderError};

/// 只接受匹配当前完成前缀的连续range；不可借参数索引把未初始化输出接到FS。
pub(in crate::canvas_wgpu::scene::environment) fn plan_access(
    plan: &RecipePlan,
    progress: CandidateProgressSnapshot,
    range: BatchRange,
) -> Result<BatchAccessPlan, CanvasRenderError> {
    let source = plan
        .recipes
        .first()
        .ok_or_else(|| invalid("环境访问没有完整recipe计划"))?
        .params
        .source_layout;
    if source[0] == 0
        || source[1] == 0
        || !source[2].is_power_of_two()
        || source[2] < PROJECTION_SIZE
        || source[3] != source[2].ilog2() + 1
        || progress.source_rows_completed > source[1]
        || progress.recipe_prefix_completed > plan.recipes.len()
        || progress.batch_pending
    {
        return Err(invalid("环境访问源布局/完成前缀不合法或仍有在途批"));
    }
    if let BatchRange::SourceRows {
        origin_y,
        row_count,
    } = range
    {
        if origin_y != progress.source_rows_completed
            || row_count == 0
            || origin_y
                .checked_add(row_count)
                .is_none_or(|end| end > source[1])
            || progress.recipe_prefix_completed != 0
        {
            return Err(invalid("环境源Copy访问不属于下一连续行范围"));
        }
        return Ok(BatchAccessPlan {
            accesses: vec![ResourceAccess {
                role: AccessRole::Panorama,
                recipe_index: None,
                mip: 0,
                face: None,
                origin: [0, origin_y],
                extent: [source[0], row_count],
                mode: AccessMode::Write,
                initialized_by: None,
            }],
        });
    }
    let BatchRange::Recipes { start, end } = range else {
        unreachable!()
    };
    if start != progress.recipe_prefix_completed
        || start >= end
        || end > plan.recipes.len()
        || progress.source_rows_completed != source[1]
    {
        return Err(invalid("环境Cook访问缺完整源或不属于下一原recipe范围"));
    }
    let mut builder = Builder::new(start);
    for (index, recipe) in plan.recipes[..end].iter().enumerate() {
        if recipe.params.source_layout != source {
            return Err(invalid("环境recipe的源布局不一致"));
        }
        builder.recipe(plan, recipe, index)?;
    }
    Ok(BatchAccessPlan {
        accesses: builder.accesses,
    })
}
