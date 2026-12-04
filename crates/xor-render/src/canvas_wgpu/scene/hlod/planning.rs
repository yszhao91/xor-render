//! 全部未来来源、边界与原目录票据在纯阶段联合准入。
use super::*;
use crate::canvas_wgpu::{
    CanvasRenderError,
    scene::{
        SceneLodPlan, SceneRenderer,
        resources::{SceneResourcePlan, SceneUpdatePlan},
    },
};
use crate::production::{HlodGraphBuffer, HlodGraphLayout, HlodMode};
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn plan_scene_hlod(
        &self,
        device: &wgpu::Device,
        future: &SceneUpdatePlan,
        lod: &SceneLodPlan,
        input: HlodFrameInputs<'_>,
    ) -> Result<HlodFramePlan, CanvasRenderError> {
        self.plan_hlod(
            device,
            future.mesh(self),
            future.hlod_catalog_lease(self),
            lod,
            input,
            |index| future.hlod_bound(self, index),
        )
    }
    pub(in crate::canvas_wgpu) fn plan_recovery_hlod(
        &self,
        device: &wgpu::Device,
        future: &SceneResourcePlan,
        lod: &SceneLodPlan,
        input: HlodFrameInputs<'_>,
    ) -> Result<HlodFramePlan, CanvasRenderError> {
        self.plan_hlod(
            device,
            future.mesh(),
            future.hlod_catalog_lease(),
            lod,
            input,
            |index| future.hlod_bound(index),
        )
    }
    fn plan_hlod(
        &self,
        device: &wgpu::Device,
        mesh: &super::super::mesh::SceneMesh,
        flat: Option<&ResourceLease>,
        lod: &SceneLodPlan,
        input: HlodFrameInputs<'_>,
        bound: impl FnMut(usize) -> Option<super::super::bounds::SceneAabb>,
    ) -> Result<HlodFramePlan, CanvasRenderError> {
        let membership = &mesh.hlod;
        let library = input.materials.unwrap_or(&self.material_library);
        let source = if membership.groups.is_empty() {
            SourceUpdate::Clear
        } else if input.refresh_sources || input.assets_changed || self.hlod.sources.is_none() {
            let cache = (!input.assets_changed)
                .then(|| self.hlod.sources.as_ref().and_then(|s| s.assets.clone()))
                .flatten();
            SourceUpdate::Replace(Box::new(HlodSources::build(
                input.scene,
                input.assets,
                library,
                membership,
                cache,
                self.hlod.world.as_ref().map(|p| p.flags.as_slice()),
                self.config.geometry_budget_bytes,
                &self.visibility_budget,
            )?))
        } else if !input.changed_objects.is_empty() {
            SourceUpdate::Delta(
                self.hlod
                    .sources
                    .as_ref()
                    .expect("已有来源目录")
                    .plan_delta(
                        input.scene,
                        input.assets,
                        library,
                        membership,
                        input.changed_objects,
                        self.config.geometry_budget_bytes,
                    )?,
            )
        } else {
            SourceUpdate::Keep
        };
        let has_views = input.views.has_renderable_views();
        let allowed = self.config.hlod_mode == HlodMode::AuthoredStatic && has_views;
        // 只有实际获准LOD producer或原Visibility目录可以做代理，不由bool猜Device能力。
        let lod_lease = lod.hlod_catalog_lease(self);
        let available = allowed && (lod_lease.is_some() || (!self.lod_enabled && flat.is_some()));
        let rows = cut::plan(
            membership,
            source.view(self.hlod.sources.as_ref()),
            &source,
            input.views,
            available,
            bound,
        )?;
        let stats = crate::production::hlod::HlodFrameDiagnostics {
            recorded: true,
            authored_group_count: rows.len() as u32,
            gpu_consumer_available: available,
            proxy_view_cut_count: rows.iter().map(|r| r[1].count_ones()).sum(),
            conservative_group_count: rows.iter().filter(|r| r[2] == 0).count() as u32,
            ..Default::default()
        };
        let selected = rows.iter().any(|r| r[1] != 0);
        let digests = std::array::from_fn(|slot| {
            if selected {
                cut::digest(&rows, slot as u32)
            } else {
                [0; 32]
            }
        });
        let rows: Arc<[cut::CutRow]> = rows.into();
        let limits = device.limits();
        let flat = if selected && !self.lod_enabled {
            flat.map(|s| {
                CatalogPlan::plan(
                    &limits,
                    &self.visibility_budget,
                    s,
                    rows.clone(),
                    self.hlod.flat.as_ref(),
                )
            })
            .transpose()?
        } else {
            None
        };
        let lod = if selected {
            lod_lease
                .map(|s| {
                    CatalogPlan::plan(
                        &limits,
                        &self.lod_budget,
                        s,
                        rows.clone(),
                        self.hlod.lod.as_ref(),
                    )
                })
                .transpose()?
        } else {
            None
        };
        let descriptor = |p: &CatalogPlan| {
            let [s, t] = p.leases();
            HlodGraphBuffer {
                source_allocation_id: s.id(),
                source_bytes: s.bytes(),
                frame_allocation_id: t.id(),
                frame_bytes: t.bytes(),
            }
        };
        let graph = if selected {
            HlodGraphLayout::new(
                membership.groups.len() as u32,
                [flat.as_ref().map(descriptor), lod.as_ref().map(descriptor)],
            )
            .map_err(|_| {
                error::map(crate::canvas_scene::CanvasHlodError::InvalidSource {
                    object_id: "<hlod-graph>".into(),
                    reason: "cut目录缺少真实同域票据",
                })
            })?
        } else {
            HlodGraphLayout::default()
        };
        Ok(HlodFramePlan {
            source,
            flat,
            lod,
            active: has_views,
            cut_digests: digests,
            graph: Arc::new(graph),
            stats,
        })
    }
}
