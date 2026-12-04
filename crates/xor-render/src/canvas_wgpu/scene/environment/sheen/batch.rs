//! Bounded沿原连续recipe前缀和真实完成，不把每帧预算扩大成完整卷积。
use super::super::{lifetime::CookCompletionToken, recipes::MAX_DISPATCH_EVALUATIONS};
use super::{owner::SheenScratch, recipes::SheenRecipes};
use crate::{canvas_wgpu::CanvasRenderError, production::EnvironmentUpdatePolicy};
use std::sync::Arc;

pub(super) struct SheenBatch {
    pub end: usize,
    pub token: CookCompletionToken,
}
pub(super) struct ScheduledSheen {
    pub scratch: Arc<SheenScratch>,
    pub range: [usize; 2],
    pub token: CookCompletionToken,
}
pub(super) fn range(
    recipes: &SheenRecipes,
    start: usize,
    policy: EnvironmentUpdatePolicy,
    maximum: u64,
) -> Result<[usize; 2], CanvasRenderError> {
    let quota = if policy == EnvironmentUpdatePolicy::Bounded {
        maximum.min(MAX_DISPATCH_EVALUATIONS)
    } else {
        maximum
    };
    let mut end = start;
    let mut work = 0u64;
    for row in &recipes.rows[start..] {
        let next = work
            .checked_add(row.evaluations)
            .ok_or(CanvasRenderError::EnvironmentCapacityOverflow)?;
        if next > quota {
            break;
        }
        work = next;
        end += 1;
    }
    if end == start && start < recipes.rows.len() {
        return Err(CanvasRenderError::EnvironmentWorkBudgetExceeded {
            required: recipes.rows[start].evaluations,
            max: quota,
        });
    }
    Ok([start, end])
}
