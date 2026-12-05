//! 句柄观察只借原类型；Option 适配使原 eager 与候选 lazy 使用相同测试正文。
use super::*;
use crate::canvas_wgpu::scene::pipeline::raster::SurfacePipelines;

trait ActualHandles {
    fn actual_handles(&self) -> Vec<wgpu::RenderPipeline>;
}
impl ActualHandles for SurfacePipelines {
    fn actual_handles(&self) -> Vec<wgpu::RenderPipeline> {
        self.handles()
    }
}
impl ActualHandles for Option<SurfacePipelines> {
    fn actual_handles(&self) -> Vec<wgpu::RenderPipeline> {
        self.as_ref()
            .map_or_else(Vec::new, SurfacePipelines::handles)
    }
}

pub(super) fn handles(renderer: &WgpuCanvasRenderer) -> Vec<wgpu::RenderPipeline> {
    renderer
        .scene
        .pipelines
        .visible
        .as_ref()
        .unwrap()
        .surface
        .actual_handles()
}

pub(super) fn count(renderer: &WgpuCanvasRenderer, key: &str) -> u64 {
    serde_json::to_value(renderer.diagnostics().scene_programs).unwrap()[key]
        .as_u64()
        .unwrap_or_else(|| panic!("required诊断字段缺失：{key}"))
}

pub(super) fn published(renderer: &WgpuCanvasRenderer, expected: usize, created: u64) {
    let handles = handles(renderer);
    assert_eq!(
        handles.len(),
        expected,
        "按实际双面/镜像槽创建；Legacy同槽两个环境模式成对存在"
    );
    for (index, handle) in handles.iter().enumerate() {
        assert!(
            !handles[..index].contains(handle),
            "每个variant必须是真实不同PSO句柄"
        );
    }
    assert_eq!(
        count(renderer, "required_visible_prepared_pipelines"),
        expected as u64
    );
    assert_eq!(
        count(renderer, "required_visible_pipeline_limit"),
        if renderer.scene.pipelines.environment_flavor == EnvironmentPipelineFlavor::LegacyModes {
            8
        } else {
            4
        }
    );
    assert_eq!(
        count(renderer, "required_visible_frame_created_pipelines"),
        created
    );
    assert_eq!(
        renderer.diagnostics().scene_programs.prepared_pipelines,
        0,
        "required不计入optional"
    );
    assert_eq!(
        renderer
            .diagnostics()
            .scene_programs
            .frame_created_pipelines,
        0
    );
}

pub(super) struct Frozen {
    cpu: super::super::super::asset_admission::Snapshot,
    buffers: Vec<wgpu::Buffer>,
    bindings: Vec<wgpu::BindGroup>,
    uniform: crate::canvas_wgpu::scene::instance_binding::SceneBindGroup,
    graph: crate::production::CompiledProductionGraph,
    diagnostics: crate::production::ProductionFrameDiagnostics,
    dirty: (bool, bool, bool),
    pending: usize,
    required: Vec<wgpu::RenderPipeline>,
    optional: super::super::programs::Programs,
}
impl Frozen {
    pub(super) fn new(renderer: &WgpuCanvasRenderer) -> Self {
        let old = super::super::super::asset_admission::snapshot(renderer);
        Self {
            cpu: old,
            buffers: super::super::super::asset_admission::object_buffers(renderer),
            bindings: super::super::super::asset_admission::material_bindings(renderer),
            uniform: renderer.scene.uniform_bind_group.clone(),
            graph: renderer.scene.graph.clone(),
            diagnostics: renderer.diagnostics().clone(),
            dirty: (
                renderer.scene_dirty,
                renderer.assets_dirty,
                renderer.lighting_dirty,
            ),
            pending: renderer.upload_pool.test_pending_transfer_count(),
            required: handles(renderer),
            optional: super::super::programs::Programs::capture(renderer),
        }
    }
    pub(super) fn unchanged(&self, renderer: &WgpuCanvasRenderer) {
        assert_eq!(
            self.cpu,
            super::super::super::asset_admission::snapshot(renderer)
        );
        assert_eq!(
            self.buffers,
            super::super::super::asset_admission::object_buffers(renderer)
        );
        assert_eq!(
            self.bindings,
            super::super::super::asset_admission::material_bindings(renderer)
        );
        assert_eq!(self.uniform, renderer.scene.uniform_bind_group);
        assert_eq!(self.graph, renderer.scene.graph);
        assert_eq!(&self.diagnostics, renderer.diagnostics());
        assert_eq!(
            self.dirty,
            (
                renderer.scene_dirty,
                renderer.assets_dirty,
                renderer.lighting_dirty
            )
        );
        assert_eq!(
            self.pending,
            renderer.upload_pool.test_pending_transfer_count()
        );
        assert_eq!(self.required, handles(renderer));
        self.optional.same(renderer);
    }
}
