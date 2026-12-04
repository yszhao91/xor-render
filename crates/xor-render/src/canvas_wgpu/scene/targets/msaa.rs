//! 主图多采样颜色与诊断入口；后处理保持单采样绑定。
use super::FrameTargets;

impl FrameTargets {
    /// 主图颜色attachment；不可绑定给既有普通Texture Shader。
    pub(in crate::canvas_wgpu::scene) fn hdr_attachment(&self) -> &wgpu::TextureView {
        self.hdr_msaa.as_ref().unwrap_or(&self.hdr)
    }

    /// 自动resolve与主图同一RenderPass完成；关闭时没有resolve目标。
    pub(in crate::canvas_wgpu::scene) fn hdr_resolve_target(&self) -> Option<&wgpu::TextureView> {
        self.hdr_msaa.as_ref().map(|_| &self.hdr)
    }

    /// 最近成功安装的真实附件采样数；不由外部宿主采样数推导。
    pub(in crate::canvas_wgpu::scene) fn scene_sample_count(&self) -> u32 {
        self.scene_sample_count
    }

    pub(in crate::canvas_wgpu::scene) fn msaa_color_capacity_bytes(&self) -> u64 {
        self.msaa_color_bytes
    }

    /// 多采样主图深度的全部容量；Disabled为零，1×深度仍计入总额度。
    pub(in crate::canvas_wgpu::scene) fn msaa_depth_capacity_bytes(&self) -> u64 {
        if self.scene_sample_count > 1 {
            self.depth_bytes
        } else {
            0
        }
    }
}
