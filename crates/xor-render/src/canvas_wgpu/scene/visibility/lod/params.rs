//! 获准帧逐视图参数：总是完整copy224B，不以上一未提交帧的修订缓存跳过。
use super::{validation, LodResourcePlan, LodVisibility};
use crate::canvas_wgpu::{scene::MAX_VIEWPORTS, uploads::FrameUploads, CanvasRenderError};

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub(in crate::canvas_wgpu::scene) struct LodViewParams {
    pub(super) view_projection: [[f32; 4]; 4],
    pub(super) counts: [u32; 4],
    pub(super) levels: [[u32; 4]; 6],
    pub(super) source_counts: [u32; 4],
    pub(super) viewport: [f32; 4],
    pub(super) history: [u32; 4],
}

impl LodViewParams {
    /// VP必须是当前clipped viewport主图实际矩阵；不能以未裁剪比例或别view槽替代。
    pub(in crate::canvas_wgpu::scene) fn new(
        plan: &LodResourcePlan,
        view: usize,
        view_projection: [[f32; 4]; 4],
        extent: [u32; 2],
        threshold_pixels: f32,
    ) -> Result<Self, CanvasRenderError> {
        Self::from_layout(
            &plan.layout,
            view,
            view_projection,
            extent,
            threshold_pixels,
        )
    }

    /// 稳定帧纯预检使用已安装资源描述，不要求重建CPU目录或GPU资源。
    pub(in crate::canvas_wgpu::scene) fn for_current(
        current: &LodVisibility,
        view: usize,
        view_projection: [[f32; 4]; 4],
        extent: [u32; 2],
        threshold_pixels: f32,
    ) -> Result<Self, CanvasRenderError> {
        Self::from_layout(
            &current.layout,
            view,
            view_projection,
            extent,
            threshold_pixels,
        )
    }

    /// 每帧权威快照的完整整数mask；零表示所有对象隐藏。
    pub(in crate::canvas_wgpu::scene) fn with_cull_mask(mut self, cull_mask: u32) -> Self {
        self.source_counts[2] = cull_mask;
        self
    }

    /// 复用176B前缀中的scan保留lane，LOD最终Count与Flat/HISM消费同一逐view政策。
    pub(in crate::canvas_wgpu::scene) fn with_visibility_distance(
        mut self,
        view: crate::canvas_wgpu::views::FrameView,
    ) -> Self {
        super::super::distance::write_view_lanes(&mut self.levels, view);
        self
    }

    /// 原224B保留scan lane只影响Count视锥包络；Select误差继续使用语义VP。
    pub(in crate::canvas_wgpu::scene) fn with_temporal_aa(mut self, enabled: bool) -> Self {
        self.levels[1][3] = u32::from(enabled);
        self
    }

    /// 第三位选择 LOD 分组空间筛选，保留精确拾取和交互位。
    pub(in crate::canvas_wgpu::scene) fn with_spatial(mut self, enabled: bool) -> Self {
        self.source_counts[3] |= u32::from(enabled) << 2;
        self
    }

    /// 显式公共ID请求要与原Actor精确fine geometry一致；TAA内部ID不假冒该请求。
    pub(in crate::canvas_wgpu::scene) fn with_terrain_precision(mut self, precision: bool) -> Self {
        self.source_counts[3] |= u32::from(precision) << 1;
        self
    }

    /// Game只忽略合法编辑交互保护；未知Meta位仍先由Shader拒绝。
    pub(in crate::canvas_wgpu::scene) fn with_interactions(mut self, enabled: bool) -> Self {
        self.source_counts[3] = u32::from(!enabled);
        self
    }

    /// 历史槽独立于本帧输出槽；进入阈值更紧，保留仍由原threshold检查。
    pub(in crate::canvas_wgpu::scene) fn with_history(
        mut self,
        token: super::HistoryViewToken,
    ) -> Self {
        self.history = token.words();
        self.viewport[3] = self.viewport[2] * 0.8;
        self
    }

    fn from_layout(
        layout: &super::layout::LodLayout,
        view: usize,
        view_projection: [[f32; 4]; 4],
        extent: [u32; 2],
        threshold_pixels: f32,
    ) -> Result<Self, CanvasRenderError> {
        if view >= MAX_VIEWPORTS
            || extent.contains(&0)
            || extent.iter().any(|value| *value > 16_777_216)
            || !threshold_pixels.is_finite()
            || threshold_pixels <= 0.0
            || threshold_pixels > 1.0e6
            || view_projection
                .iter()
                .flatten()
                .any(|x| !x.is_finite() || x.abs() > 1.0e12)
        {
            return Err(validation::invalid());
        }
        // LOD剔除mask已有专用字段；此保留lane指向完整不可变目录之后的HLOD记录。
        let mut levels = layout.scan.levels;
        levels[0][3] = (layout.sizes[2] / 32) as u32;
        Ok(Self {
            view_projection,
            history: [0; 4],
            counts: [
                layout.candidate_count,
                layout.bin_count,
                view as u32,
                view as u32 * layout.candidate_count,
            ],
            levels,
            source_counts: [layout.source_count, layout.error_count, u32::MAX, 0],
            viewport: [
                extent[0] as f32 * 0.5,
                extent[1] as f32 * 0.5,
                threshold_pixels,
                0.0,
            ],
        })
    }
}

impl LodVisibility {
    /// 接收同资源版本的已验证参数；root在共同准入前完成new，提交阶段不再fallible。
    pub(in crate::canvas_wgpu::scene) fn write_params(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        params: &LodViewParams,
    ) {
        debug_assert_eq!(params.source_counts[0], self.layout.source_count);
        debug_assert_eq!(params.counts[0], self.layout.candidate_count);
        // Copy/replay依赖不能随着无绘制帧的Read票据一起提前退出。
        uploads.retain_resource(self.leases[7].clone());
        uploads.write(
            encoder,
            &self.params,
            u64::from(params.counts[2]) * self.layout.stride,
            bytemuck::bytes_of(params),
        );
    }
}
