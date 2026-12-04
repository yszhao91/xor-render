//! 最多16个完整逻辑ID；token不靠hash或物理输出槽推断。
use crate::canvas::RenderCanvasProfile;
use crate::canvas_wgpu::scene::MAX_VIEWPORTS;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::canvas_wgpu::scene) struct HistoryViewToken {
    pub(super) slot: u32,
    pub(super) token: u64,
}

impl HistoryViewToken {
    pub(in crate::canvas_wgpu::scene) fn words(self) -> [u32; 4] {
        [
            self.slot,
            self.token as u32,
            (self.token >> 32) as u32,
            u32::from(self.token != 0),
        ]
    }
}

#[derive(Clone)]
pub(super) struct ViewIdentity {
    pub(super) id: Arc<str>,
    pub(super) profile: RenderCanvasProfile,
    pub(super) cull_mask: u32,
    pub(super) signature: ViewSignature,
    pub(super) token: u64,
}

/// 只比较影响历史的投影/绑定身份；连续pose运动不逐帧清合法滞回。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ViewSignature {
    pub(super) projection: [u32; 4],
    pub(super) extent: [u32; 2],
    pub(super) projection_extent: [u32; 2],
    pub(super) cut_revision: u64,
    pub(super) inherited_camera: bool,
    pub(super) interactions: bool,
    /// 关闭为0；有效正f32的完整bits，无近似阈值导致错误历史复用。
    pub(super) visibility_distance: u32,
}

pub(in crate::canvas_wgpu::scene) struct LodViewHistory {
    pub(super) entries: [Option<ViewIdentity>; MAX_VIEWPORTS],
    pub(super) next_token: u64,
}

impl Default for LodViewHistory {
    fn default() -> Self {
        Self {
            entries: std::array::from_fn(|_| None),
            next_token: 0,
        }
    }
}

pub(in crate::canvas_wgpu::scene) struct LodViewHistoryPlan {
    pub(super) entries: [Option<ViewIdentity>; MAX_VIEWPORTS],
    pub(super) next_token: u64,
    pub(super) views: [HistoryViewToken; MAX_VIEWPORTS],
}

impl LodViewHistoryPlan {
    pub(in crate::canvas_wgpu::scene) fn for_view(&self, slot: usize) -> HistoryViewToken {
        self.views[slot]
    }
}

impl LodViewHistory {
    /// 成功整帧准入后安装；这不是GPU历史推进，取消后至多重新冷启动。
    pub(in crate::canvas_wgpu::scene) fn commit(&mut self, plan: LodViewHistoryPlan) {
        self.entries = plan.entries;
        self.next_token = plan.next_token;
    }
}
