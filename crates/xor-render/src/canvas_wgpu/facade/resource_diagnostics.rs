//! 查询不会轮询GPU、消费日志、保留额外资源owner或改变作者状态。
use super::WgpuCanvasRenderer;
impl WgpuCanvasRenderer {
    /// 当前各账本独立读数和最近成功编码统计并列；不是同一原子事务/物理VRAM。
    /// 原target域完整包含TAA颜色历史，原scene_tables域完整包含刚体历史。
    pub fn resource_diagnostics(&self) -> crate::production::RendererResourceSnapshot {
        self.scene
            .resource_diagnostics(self.upload_pool.resource_snapshot())
    }
}
