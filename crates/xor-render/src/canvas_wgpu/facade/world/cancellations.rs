//! 坐标域退休只取消交互；取消量携带旧框架，不能被新原点误解释。
use super::{CanvasInputOutcome, CanvasInteractionMode, CanvasWorldFrame, WgpuCanvasRenderer};
use crate::canvas_wgpu::{
    interaction::SceneInteractionController, view_interaction::ViewInteractions,
};

/// 重定位或旧局部入口替换时终止的宿主预览事务。
/// outcome 中的点仍在本条 world_frame 的局部域；移动量、角度和比例不平移。
#[derive(Debug, Clone, PartialEq)]
pub struct CanvasWorldCancellation {
    pub world_frame: CanvasWorldFrame,
    /// None 为旧单视口交互，Some 为当时实际显式视图身份。
    pub view_id: Option<String>,
    pub outcome: CanvasInputOutcome,
}

impl WgpuCanvasRenderer {
    /// 取走尚未交付的坐标域取消。宿主必须消费 Cancel 回滚其拥有的预览事务，
    /// 并使用各条旧 world_frame 解释位置，不能套用 renderer 当前原点。
    /// 一条取消只交付一次；没有活动预览的重定位不产生空条目。
    pub fn take_world_cancellations(&mut self) -> Vec<CanvasWorldCancellation> {
        std::mem::take(&mut self.pending_world_cancellations)
    }

    pub(in crate::canvas_wgpu) fn retire_world_interactions(&mut self) {
        self.pending_world_cancellations.extend(capture(
            self.world_frame,
            &mut self.interaction,
            &mut self.view_interactions,
        ));
        self.camera.clear_pointer_gesture();
        // 平面位置属于旧局部域；宿主须按新框架显式重新绑定世界工作平面。
        self.interaction_mode = CanvasInteractionMode::Navigate;
    }
}

pub(super) fn capture(
    frame: CanvasWorldFrame,
    single: &mut SceneInteractionController,
    views: &mut ViewInteractions,
) -> Vec<CanvasWorldCancellation> {
    let mut cancellations = Vec::new();
    let outcome = single.cancel();
    *single = Default::default();
    if outcome != CanvasInputOutcome::default() {
        cancellations.push(CanvasWorldCancellation {
            world_frame: frame,
            view_id: None,
            outcome,
        });
    }
    cancellations.extend(
        views
            .take_coordinate_cancellations()
            .into_iter()
            .map(|(id, outcome)| CanvasWorldCancellation {
                world_frame: frame,
                view_id: Some(id),
                outcome,
            }),
    );
    cancellations
}
