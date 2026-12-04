//! 同逻辑view的实际代理切换使姿态/颜色历史保守失效，仍由原participant提交。
use super::plan::{PlannedFrame, SceneTemporalPlan};
impl SceneTemporalPlan {
    pub(in crate::canvas_wgpu) fn with_hlod_cut(
        mut self,
        cut: &super::super::hlod::HlodFramePlan,
    ) -> Self {
        if let Some(PlannedFrame::Motion(frame)) = &mut self.frame {
            for view in &mut frame.views {
                view.key.hlod_cut = cut.cut_digest(view.slot);
            }
        }
        self
    }
}
