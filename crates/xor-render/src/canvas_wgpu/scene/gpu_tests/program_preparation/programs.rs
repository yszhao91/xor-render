//! 程序身份使用真实句柄和闭合owner；不把计数或裸Device局部ID冒充native编译证据。
use super::*;
use crate::canvas_wgpu::scene::{
    draw_count::DrawCountProgramSnapshot, shadow_casters::CasterProgram,
};

pub(super) struct Programs {
    caster: Option<Arc<CasterProgram>>,
    count: Option<DrawCountProgramSnapshot>,
    count_creations: u64,
    transparent: Option<[wgpu::RenderPipeline; 8]>,
    lod: Option<[wgpu::ComputePipeline; 5]>,
    m1: Option<([wgpu::ComputePipeline; 5], [wgpu::RenderPipeline; 4])>,
}

impl Programs {
    pub(super) fn capture(renderer: &WgpuCanvasRenderer) -> Self {
        let scene = &renderer.scene;
        Self {
            caster: scene.caster_program.clone(),
            count: scene
                .draw_count_program_cache
                .as_ref()
                .and_then(|cache| cache.test_snapshot()),
            count_creations: scene
                .draw_count_program_cache
                .as_ref()
                .map_or(0, |cache| cache.program_creation_count()),
            transparent: scene.pipelines.transparent.as_ref().map(|program| {
                std::array::from_fn(|index| {
                    program
                        .get(
                            (index % 4) / 2 == 1,
                            index % 2 == 1,
                            if index < 4 {
                                crate::canvas_scene::EnvironmentMode::Preview
                            } else {
                                crate::canvas_scene::EnvironmentMode::Disabled
                            },
                        )
                        .clone()
                })
            }),
            lod: scene
                .lod_pipelines
                .as_ref()
                .map(|program| program.test_compute_pipelines()),
            m1: scene.occlusion.test_program_pipelines(),
        }
    }

    pub(super) fn same(&self, renderer: &WgpuCanvasRenderer) {
        let now = Self::capture(renderer);
        assert_eq!(self.transparent, now.transparent);
        assert_eq!(self.lod, now.lod);
        assert_eq!(self.m1, now.m1);
        assert_eq!(self.count_creations, now.count_creations);
        match (&self.caster, &now.caster) {
            (Some(old), Some(new)) => same_caster(old, new),
            (None, None) => {}
            _ => panic!("失败或稳定帧不得改变caster程序缓存"),
        }
        match (&self.count, &now.count) {
            (Some(old), Some(new)) => assert!(old.same_program(new)),
            (None, None) => {}
            _ => panic!("失败或稳定帧不得发布Count候选"),
        }
    }

    pub(super) fn empty(&self) {
        assert!(self.caster.is_none() && self.count.is_none());
        assert!(self.transparent.is_none() && self.lod.is_none() && self.m1.is_none());
        assert_eq!(self.count_creations, 0);
    }

    pub(super) fn actual(renderer: &WgpuCanvasRenderer, ctx: &Arc<GpuContext>) -> Self {
        let result = Self::capture(renderer);
        assert!(result.transparent.is_some());
        let lod = renderer.scene.config.gpu_mesh_lod;
        let m1 = renderer.scene.config.gpu_occlusion_producer;
        assert!(!(lod && m1), "原生产合同的LOD/M1互斥不能由夹具绕过");
        assert_eq!(result.lod.is_some(), lod);
        assert_eq!(result.m1.is_some(), m1);
        let owner = renderer
            .scene
            .shadow_casters
            .as_ref()
            .unwrap()
            .test_program();
        same_caster(result.caster.as_ref().unwrap(), &owner);
        if lod {
            assert!(renderer.scene.lod.is_some() && !renderer.scene.mesh.lod.sources.is_empty());
        }
        if m1 {
            assert!(renderer.diagnostics().occlusion_producer.seed_candidates > 0);
        }
        // 此夹具只有LOD目录有兼容多命令chunk；设备能力不能冒充实际Count需求。
        if lod && ctx.indexed_indirect_count_support().max_count().is_some() {
            assert!(result.count.as_ref().unwrap().same_context(ctx));
            assert!(
                renderer
                    .diagnostics()
                    .work
                    .multi_draw_indexed_indirect_count_calls
                    > 0
            );
        } else {
            assert!(result.count.is_none());
            assert_eq!(result.count_creations, 0);
            assert_eq!(
                renderer
                    .diagnostics()
                    .work
                    .multi_draw_indexed_indirect_count_calls,
                0
            );
        }
        result
    }

    pub(super) fn weak_caster(&self) -> std::sync::Weak<CasterProgram> {
        Arc::downgrade(self.caster.as_ref().unwrap())
    }

    pub(super) fn save(&self, label: &str) {
        f::json(
            label,
            serde_json::json!({"caster":self.caster.is_some(),"caster_compute_pso":if self.caster.is_some(){4}else{0},
            "caster_raster_pso":if self.caster.is_some(){6}else{0},"caster_layouts":if self.caster.is_some(){2}else{0},
            "count":self.count.is_some(),"count_bundle_creation_calls":self.count_creations,
            "transparent":self.transparent.is_some(),"lod":self.lod.is_some(),"m1":self.m1.is_some(),
            "boundary":"实际有限程序owner/句柄，不是driver编译计数、全变体或FPS"}),
        );
    }
}

fn same_caster(old: &Arc<CasterProgram>, new: &Arc<CasterProgram>) {
    assert!(Arc::ptr_eq(old, new));
    assert_eq!(old.test_compute_pipelines(), new.test_compute_pipelines());
    assert_eq!(old.test_raster_pipelines(), new.test_raster_pipelines());
    assert_eq!(old.test_layouts(), new.test_layouts());
}
