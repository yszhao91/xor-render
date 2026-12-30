//! 与原始 visible/args 和压缩目录同寿命。只跳过可证明等价的 GPU 写入。
use super::{params::CullParams, VisibilityScene};
use crate::canvas::RenderCanvasProfile;
use crate::canvas_wgpu::{
    scene::{SceneRenderer, MAX_VIEWPORTS},
    uploads::{FrameUploads, UploadTicket},
    views::FrameViewsPlan,
};

#[derive(Default)]
pub(super) struct VisibilityHistory {
    /// 同一输出分配一旦交给无序的裸编码器，就不能证明后续队列上的最后写入者。
    untracked: bool,
    writer: Option<UploadTicket>,
    revision: Option<(u64, u64, [u64; 3])>,
    counted: [bool; MAX_VIEWPORTS],
    views: Vec<CullParams>,
}

impl VisibilityHistory {
    pub(super) fn invalidate_count(&mut self) {
        self.writer = None;
    }
}

impl VisibilityScene {
    fn remember(
        &mut self,
        signature: (u64, u64, [u64; 3]),
        counted: [bool; MAX_VIEWPORTS],
        views: &FrameViewsPlan,
        writer: UploadTicket,
    ) -> bool {
        // 使用真实上传的 176 B ABI，保留矩阵、槽位、距离和整数层，无哈希碰撞。
        let mut same = self.previous.revision == Some(signature)
            && self.previous.counted == counted
            && self
                .previous
                .writer
                .as_ref()
                .is_some_and(UploadTicket::is_submitted);
        let mut i = 0;
        for view in views
            .views()
            .iter()
            .filter(|v| v.profile != RenderCanvasProfile::Cad)
        {
            let params = CullParams::for_view(self, *view);
            if let Some(old) = self.previous.views.get_mut(i) {
                if bytemuck::bytes_of(old) != bytemuck::bytes_of(&params) {
                    same = false;
                    *old = params;
                }
            } else {
                same = false;
                self.previous.views.push(params);
            }
            i += 1;
        }
        same &= i == self.previous.views.len() && i != 0;
        self.previous.views.truncate(i);
        if !same {
            self.previous.revision = Some(signature);
            self.previous.counted = counted;
            self.previous.writer = Some(writer);
        }
        same
    }
}

impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn reuse_visibility(
        &mut self,
        uploads: &FrameUploads<'_>,
        views: &FrameViewsPlan,
    ) -> bool {
        let Some(scene) = self.visibility.as_mut().and_then(|v| v.scene.as_mut()) else {
            return false;
        };
        let Some(ticket) = uploads.recording_ticket() else {
            scene.previous.untracked = true;
            return false;
        };
        // 下列路径有另外的动态输入、独立生产者或回读要求，继续完整执行。
        let source = self.shadow_cache_frame.filter(|f| {
            !scene.previous.untracked
                && !self.lod_enabled
                && scene.hierarchy.is_none()
                && self.hlod.flat().is_none()
                && f.scene_revision != u64::MAX
                && self.mesh.skinning.actors.is_empty()
                && self.mesh.wind_recipes.is_empty()
                && self.mesh.dynamic_draw_bounds.is_empty()
                && views
                    .views()
                    .iter()
                    .all(|v| self.occlusion_consumer.binding(v.output_slot).is_none())
                && !(cfg!(debug_assertions)
                    && std::env::var_os("XOR_RENDER_RECOMPUTE_VISIBILITY").is_some())
        });
        let Some(frame) = source else {
            scene.previous.writer = None;
            return false;
        };
        // 由 Temporal 参与者拒绝乱序提交。丢弃的帧没有回执，下一帧必须重算。
        scene.remember(
            (
                frame.scene_revision,
                frame.asset_revision,
                frame.world_origin,
            ),
            self.draw_count_active_views,
            views,
            ticket,
        )
    }
}
