//! 观察实际槽，不把canonical handles向量前缀当迟到插入身份。
use super::*;
pub(super) fn count(renderer: &WgpuCanvasRenderer, key: &str) -> u64 {
    serde_json::to_value(renderer.diagnostics().scene_programs).unwrap()[key]
        .as_u64()
        .unwrap()
}
pub(super) fn published(renderer: &WgpuCanvasRenderer, mask: u8, created: u8, legacy: bool) {
    let factor = if legacy { 2 } else { 1 };
    assert_eq!(renderer.scene.pipelines.surface.prepared_mask(), mask);
    let handles = renderer.scene.pipelines.surface.handles();
    assert_eq!(handles.len(), (mask.count_ones() * factor) as usize);
    for (index, handle) in handles.iter().enumerate() {
        assert!(!handles[..index].contains(handle));
    }
    assert_eq!(
        count(renderer, "required_direct_prepared_mask"),
        u64::from(mask)
    );
    assert_eq!(
        count(renderer, "required_direct_prepared_pipelines"),
        u64::from(mask.count_ones() * factor)
    );
    assert_eq!(
        count(renderer, "required_direct_frame_created_mask"),
        u64::from(created)
    );
    assert_eq!(
        count(renderer, "required_direct_frame_created_pipelines"),
        u64::from(created.count_ones() * factor)
    );
    assert_eq!(
        count(renderer, "required_direct_pipeline_limit"),
        if legacy { 8 } else { 4 }
    );
}
pub(super) fn slot(
    renderer: &WgpuCanvasRenderer,
    index: usize,
    mode: EnvironmentMode,
) -> wgpu::RenderPipeline {
    renderer
        .scene
        .pipelines
        .surface
        .get(index & 2 != 0, index & 1 != 0, mode)
        .clone()
}
pub(super) struct Frozen {
    original: visible_observation::Frozen,
    direct: Vec<wgpu::RenderPipeline>,
    mask: u8,
}
impl Frozen {
    pub(super) fn new(renderer: &WgpuCanvasRenderer) -> Self {
        Self {
            original: visible_observation::Frozen::new(renderer),
            direct: renderer.scene.pipelines.surface.handles(),
            mask: renderer.scene.pipelines.surface.prepared_mask(),
        }
    }
    pub(super) fn unchanged(&self, renderer: &WgpuCanvasRenderer) {
        self.original.unchanged(renderer);
        assert_eq!(self.mask, renderer.scene.pipelines.surface.prepared_mask());
        assert_eq!(self.direct, renderer.scene.pipelines.surface.handles());
    }
}
