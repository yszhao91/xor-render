//! 只选择原连续源行或原recipe切片；完成回执由运行时固定，不在纯选择里读取Atomic。
use super::super::layout::capacity_overflow;
use super::{
    types::{
        BatchInputs, BatchPlan, BatchRange, FRAME_EVALUATION_QUOTA, SOURCE_COPY_QUOTA,
        TOTAL_EVALUATION_QUOTA,
    },
    upload_plan::plan_source_rows,
};
use crate::canvas_wgpu::CanvasRenderError;

/// None表示NoRender、已有在途批、source journal阻塞或全部完成；不消耗任何身份。
pub(in crate::canvas_wgpu::scene::environment) fn select(
    input: BatchInputs<'_>,
) -> Result<Option<BatchPlan>, CanvasRenderError> {
    let height = input.source_extent[1];
    let progress = input.progress;
    if input.quota.source_copy_bytes > SOURCE_COPY_QUOTA
        || input.quota.frame_evaluations > FRAME_EVALUATION_QUOTA
        || input.replay.source_bytes > input.quota.source_copy_bytes
        || (!input.replay.has_source_journal && input.replay.source_bytes != 0)
    {
        return Err(invalid("环境源Copy重放或请求额度超过固定分帧合同"));
    }
    if progress.source_rows_completed > height
        || progress.recipe_prefix_completed > input.recipes.recipes.len()
        || (progress.source_rows_completed < height && progress.recipe_prefix_completed != 0)
    {
        return Err(invalid("环境完成前缀越界或在源行完成前推进Cook"));
    }
    let payload_len = u64::from(input.source_extent[0])
        .checked_mul(u64::from(height))
        .and_then(|n| n.checked_mul(8))
        .ok_or_else(capacity_overflow)?;
    // 即使NoRender也先验证真实D2/池块与全局总工作，不能把非法请求藏在等待分支。
    let first_row = plan_source_rows(
        input.source_extent,
        0..1,
        payload_len,
        input.limits,
        input.max_chunk_bytes,
    )?;
    let total = input
        .recipes
        .recipes
        .iter()
        .try_fold(0_u64, |sum, recipe| {
            if recipe.evaluations == 0 || recipe.params.source_layout[..2] != input.source_extent {
                return Err(invalid("环境recipe评估次数为空或完整源尺寸不一致"));
            }
            sum.checked_add(recipe.evaluations)
                .ok_or_else(capacity_overflow)
        })?;
    if total != input.recipes.evaluations || input.recipes.recipes.is_empty() {
        return Err(invalid("环境完整recipe评估总值与纯计划不一致"));
    }
    if total > TOTAL_EVALUATION_QUOTA {
        return Err(CanvasRenderError::EnvironmentWorkBudgetExceeded {
            required: total,
            max: TOTAL_EVALUATION_QUOTA,
        });
    }
    if !input.has_renderable_views || progress.batch_pending {
        return Ok(None);
    }
    if progress.source_rows_completed < height {
        if input.replay.has_source_journal || input.quota.source_copy_bytes == 0 {
            return Ok(None);
        }
        let remaining = input
            .quota
            .source_copy_bytes
            .checked_sub(input.replay.source_bytes)
            .ok_or_else(capacity_overflow)?;
        let rows = remaining / u64::from(first_row.stride);
        if rows == 0 {
            return Err(invalid("环境单行Copy不能放入当前源字节额度"));
        }
        let count = rows.min(u64::from(height - progress.source_rows_completed));
        let count = u32::try_from(count).map_err(|_| capacity_overflow())?;
        let end = progress
            .source_rows_completed
            .checked_add(count)
            .ok_or_else(capacity_overflow)?;
        let rows = plan_source_rows(
            input.source_extent,
            progress.source_rows_completed..end,
            payload_len,
            input.limits,
            input.max_chunk_bytes,
        )?;
        return Ok(Some(BatchPlan {
            range: BatchRange::SourceRows {
                origin_y: rows.origin_y,
                row_count: rows.row_count,
            },
            source_copy_bytes: rows.padded_bytes,
            staging_bytes: rows.staging_bytes,
            evaluation_count: 0,
            recipe_count: 0,
        }));
    }
    let start = progress.recipe_prefix_completed;
    let mut end = start;
    let mut evaluations = 0_u64;
    for recipe in &input.recipes.recipes[start..] {
        let next = evaluations
            .checked_add(recipe.evaluations)
            .ok_or_else(capacity_overflow)?;
        if next > input.quota.frame_evaluations {
            if end == start {
                return Err(CanvasRenderError::EnvironmentWorkBudgetExceeded {
                    required: recipe.evaluations,
                    max: input.quota.frame_evaluations,
                });
            }
            break;
        }
        evaluations = next;
        end = end.checked_add(1).ok_or_else(capacity_overflow)?;
    }
    if start == end {
        return Ok(None);
    }
    Ok(Some(BatchPlan {
        range: BatchRange::Recipes { start, end },
        source_copy_bytes: 0,
        staging_bytes: 0,
        evaluation_count: evaluations,
        recipe_count: u32::try_from(end - start).map_err(|_| capacity_overflow())?,
    }))
}

fn invalid(reason: &'static str) -> CanvasRenderError {
    CanvasRenderError::InvalidEnvironment { reason }
}
