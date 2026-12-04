//! 同一成功编码帧的按需输出及真实Texture池事实，费用不重复加入target账本。
use super::SceneRenderer;
impl SceneRenderer {
    pub(super) fn update_shared_surface_diagnostics(&mut self) {
        let pool = self.target_pool.snapshot();
        self.diagnostics.attachment_pool = crate::production::FrameAttachmentPoolDiagnostics {
            recorded: true,
            cached_textures: pool.cached_textures,
            idle_textures: pool.idle_textures,
            cached_bytes: pool.cached_bytes,
            idle_bytes: pool.idle_bytes,
            created_textures: pool.created_textures,
            reused_textures: pool.reused_textures,
            evicted_textures: pool.evicted_textures,
        };
        let layout = self.graph.auxiliary_outputs_layout();
        let requested = layout
            .views()
            .iter()
            .fold(crate::canvas::CanvasAuxiliaryOutputs::NONE, |mask, view| {
                mask.union(view.requested)
            });
        self.diagnostics.shared_surface = crate::production::SharedSurfaceDiagnostics {
            recorded: true,
            produced_view_count: layout.views().len() as u32,
            requested,
            texture_capacity_bytes: self
                .targets
                .as_ref()
                .and_then(|targets| targets.auxiliary.as_ref())
                .map_or(0, |auxiliary| auxiliary.logical_bytes()),
            identity_capacity_bytes: self
                .surface_identity
                .as_ref()
                .map_or(0, |owner| owner.logical_bytes()),
            source_object_count: self
                .surface_identity
                .as_ref()
                .map_or(0, |owner| owner.lookup().len().saturating_sub(1) as u32),
        };
    }
}
