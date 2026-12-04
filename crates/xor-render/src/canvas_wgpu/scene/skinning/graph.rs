//! 只从纯计划/复用owner和future rest同账本票据生成图范围。
use super::plan::{PlannedPage, SkinningFramePlan};
use crate::{
    canvas_wgpu::{
        CanvasRenderError,
        resource_budget::ResourceLease,
        scene::{SceneFrameGraphPlan, SceneRenderer},
    },
    production::{
        SkinningGraphBuffer as B, SkinningGraphJob as J, SkinningGraphLayout,
        SkinningGraphLedger as L, SkinningGraphPage as P,
    },
};
use std::sync::Arc;
impl SkinningFramePlan {
    pub(in crate::canvas_wgpu) fn graph_layout(
        &self,
        rest: impl Fn(usize) -> ResourceLease,
    ) -> Result<Arc<SkinningGraphLayout>, CanvasRenderError> {
        if !self.render {
            return Ok(Arc::default());
        }
        let desc = |lease: &ResourceLease, ledger| B {
            allocation_id: lease.id(),
            logical_bytes: lease.bytes(),
            ledger,
        };
        let mut pages = Vec::new();
        let count = self
            .reuse
            .as_ref()
            .map_or(self.pages.len(), |r| r.pages.len());
        for slot in 0..count {
            let fields = self
                .reuse
                .as_ref()
                .and_then(|r| r.pages[slot].as_ref())
                .map(|p| {
                    (
                        desc(&p.vertices.lease, L::Geometry),
                        desc(&p.positions.lease, L::Geometry),
                        None,
                    )
                })
                .or_else(|| {
                    self.pages
                        .get(slot)
                        .and_then(Option::as_ref)
                        .map(|p| match p {
                            PlannedPage::Reuse(p) => (
                                desc(&p.vertices.lease, L::Geometry),
                                desc(&p.positions.lease, L::Geometry),
                                None,
                            ),
                            PlannedPage::Create { leases, seed, .. } => (
                                desc(&leases[0], L::Geometry),
                                desc(&leases[1], L::Geometry),
                                seed.as_ref().map(|p| {
                                    [
                                        desc(&p.vertices.lease, L::Geometry),
                                        desc(&p.positions.lease, L::Geometry),
                                    ]
                                }),
                            ),
                        })
                });
            if let Some((vertices, positions, seed)) = fields {
                pages.push(P {
                    slot: slot as u32,
                    rest: desc(&rest(slot), L::Geometry),
                    vertices,
                    positions,
                    seed,
                    previous: self
                        .previous
                        .get(slot)
                        .and_then(Option::as_ref)
                        .map(|l| desc(l, L::Geometry)),
                });
            }
        }
        let mut jobs: Vec<_> = self
            .jobs
            .iter()
            .map(|j| J {
                page: j.page as u32,
                rows: desc(
                    j.rows_owner
                        .as_ref()
                        .map(|o| &o.lease)
                        .unwrap_or_else(|| j.leases[0].as_ref().unwrap()),
                    L::SceneTable,
                ),
                palette: desc(j.leases[1].as_ref().unwrap(), L::SceneTable),
                params: desc(j.leases[2].as_ref().unwrap(), L::SceneTable),
                morph: self
                    .morph_owners
                    .iter()
                    .find(|(actor, _)| *actor == j.actor)
                    .map(|(_, o)| desc(&o.lease, L::Geometry))
                    .or_else(|| {
                        self.morph_leases
                            .iter()
                            .find(|(actor, _)| *actor == j.actor)
                            .map(|(_, lease)| desc(lease, L::Geometry))
                    }),
            })
            .collect();
        for (slot, page) in self.pages.iter().enumerate() {
            if let Some(PlannedPage::Create {
                initializer: Some((lease, _)),
                ..
            }) = page
            {
                let existing = jobs
                    .iter()
                    .find(|j| j.page == slot as u32)
                    .expect("初始化页有实际动态影响");
                jobs.push(J {
                    page: slot as u32,
                    rows: existing.rows,
                    palette: existing.palette,
                    params: desc(lease, L::SceneTable),
                    morph: None, // 初始化分支palette_count=0，不读取差值银行。
                });
            }
        }
        SkinningGraphLayout::new(pages, jobs)
            .map(Arc::new)
            .map_err(|_| super::budget::invalid("蒙皮实际图资源范围无法获准"))
    }
}
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn plan_skinning_frame_graph(
        &self,
        plan: SceneFrameGraphPlan,
        layout: Arc<SkinningGraphLayout>,
    ) -> Result<SceneFrameGraphPlan, CanvasRenderError> {
        let current = match &plan {
            SceneFrameGraphPlan::NoRender => return Ok(plan),
            SceneFrameGraphPlan::Reuse => &self.graph,
            SceneFrameGraphPlan::Replace(g) => g,
        };
        if current.skinning_layout() == &layout {
            return Ok(plan);
        }
        let mut config = self.config;
        config.gpu_visibility = self.visibility.is_some()
            || current.mesh_lod_state() == crate::production::MeshLodGraphState::Render;
        config.gpu_spatial_visibility = self.diagnostics.capabilities.gpu_spatial_visibility;
        config.gpu_local_lights = self.local_lighting.compute.is_some();
        current
            .clone()
            .with_skinning_resources(config, layout)
            .map(|g| SceneFrameGraphPlan::Replace(Box::new(g)))
            .map_err(|_| super::budget::invalid("蒙皮联合帧图无法获准"))
    }
}
