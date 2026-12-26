//! 构造期固定Uniform共同准入；失败时尚未创建任何实际GPU资源。
use super::super::{PostProcessor, view_uniforms::ViewUniformLayout};
use crate::canvas_wgpu::{
    CanvasRenderError,
    resource_budget::{ResourceBudget, ResourceBudgetError, ResourceLease},
};

pub(super) struct UniformSeed {
    pub(super) budget: ResourceBudget,
    pub(super) layout: ViewUniformLayout,
    pub(super) scene: ResourceLease,
    pub(super) post: ResourceLease,
}

impl UniformSeed {
    pub(super) fn plan(limits: &wgpu::Limits, limit: u64) -> Result<Self, CanvasRenderError> {
        let layout = ViewUniformLayout::plan(limits)?;
        let post_bytes = PostProcessor::uniform_capacity(limits)?;
        let bytes = layout
            .bytes()
            .checked_add(post_bytes)
            .ok_or(CanvasRenderError::FrameTargetCapacityOverflow)?;
        let budget = if limit == crate::production::ProductionRendererConfig::AUTO_TARGET_BUDGET {
            ResourceBudget::elastic()
        } else {
            ResourceBudget::with_initial(limit, 0).0
        };
        let mut reservation = budget.reserve(bytes).map_err(|error| match error {
            ResourceBudgetError::Capacity {
                required_bytes,
                limit_bytes,
            } => CanvasRenderError::GpuResourceBudgetExceeded {
                resource: "固定Scene/Post逐视图Uniform",
                requested_bytes: bytes,
                reserved_bytes: required_bytes - bytes,
                max_bytes: limit_bytes,
            },
            _ => CanvasRenderError::FrameTargetCapacityOverflow,
        })?;
        let scene = reservation
            .lease(layout.bytes())
            .map_err(|_| CanvasRenderError::FrameTargetCapacityOverflow)?;
        let post = reservation
            .lease(post_bytes)
            .map_err(|_| CanvasRenderError::FrameTargetCapacityOverflow)?;
        Ok(Self {
            budget,
            layout,
            scene,
            post,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_layers_typed_uniform_joint_seed_charges_actual_low_alignment_without_quota_raise() {
        let limits = wgpu::Limits {
            min_uniform_buffer_offset_alignment: 16,
            ..Default::default()
        };
        // ABI14 的 Scene 768B 与 Post 64B 各16槽。低对齐总计13,312B，少1B拒绝。
        assert!(matches!(
            UniformSeed::plan(&limits, 13_311),
            Err(CanvasRenderError::GpuResourceBudgetExceeded {
                requested_bytes: 13_312,
                reserved_bytes: 0,
                max_bytes: 13_311,
                ..
            })
        ));
        let admitted = UniformSeed::plan(&limits, 13_312).unwrap();
        assert_eq!(admitted.scene.bytes(), 12_288);
        assert_eq!(admitted.post.bytes(), 1_024);
        assert_eq!(admitted.layout.bytes(), admitted.scene.bytes());
        let default = UniformSeed::plan(&wgpu::Limits::default(), 16_384).unwrap();
        assert_eq!(default.scene.bytes() + default.post.bytes(), 16_384);
    }

    #[test]
    fn frame_history_grows_past_old_default_and_refunds_without_invalidating_readers() {
        let limits = wgpu::Limits::default();
        let auto = crate::production::ProductionRendererConfig::default().target_budget_bytes;
        // 一组 4K 历史输入与候选的全活费用。只测收费与退役，不申请等量设备内存。
        let history = 2 * 17 * 3840 * 2160 + 4096;
        let first = 965_608_000;
        for mode in [auto, 1 << 30] {
            let seed = UniformSeed::plan(&limits, mode).unwrap();
            let budget = seed.budget.clone();
            let fixed = budget.used_bytes();
            let bytes = first - fixed;
            let old = budget.reserve(bytes).unwrap().lease(bytes).unwrap();
            assert_eq!(budget.used_bytes(), first);
            let mut pool = crate::canvas_wgpu::scene::targets::AttachmentPool::default();
            let request = pool.reserve(&budget, history);
            if mode == auto {
                let mut ticket = request.unwrap();
                assert_eq!(budget.limit_bytes(), first + history);
                let reader = ticket.lease(history).unwrap();
                drop((ticket, old));
                assert_eq!(budget.used_bytes(), fixed + history);
                assert!(matches!(
                    budget.reserve(u64::MAX),
                    Err(ResourceBudgetError::ArithmeticOverflow)
                ));
                drop(reader);
                assert_eq!(budget.used_bytes(), fixed);
            } else {
                assert!(matches!(request, Err(ResourceBudgetError::Capacity { .. })));
                assert_eq!(budget.used_bytes(), first);
                assert_eq!(budget.limit_bytes(), mode);
            }
        }
    }
}
