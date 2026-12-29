//! Count只在实际Render获准候选域后计划；数据/额度错误仍发生在最终Scope之前。
use super::super::{
    draw_count::{AdmittedDrawCountPlan, DrawCountSourceKind},
    mesh::SceneMesh,
    resources::{SceneResourcePlan, SceneUpdatePlan},
    SceneLodPlan, SceneRenderer,
};
use super::demand::DrawCountDemand;
use super::{graph, SceneDrawCountPlan};
use crate::canvas_wgpu::{
    resource_budget::{ResourceBudget, ResourceLease},
    views::FrameViewsPlan,
    CanvasRenderError,
};

impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn authorize_draw_count(
        &mut self,
        context: &std::sync::Arc<xor_gpu::GpuContext>,
    ) {
        let support = context.indexed_indirect_count_support();
        let enabled = self.diagnostics.capabilities.gpu_multi_draw
            && (self.visibility.is_some() || self.lod_enabled);
        self.draw_count_limit = support.max_count().filter(|_| enabled);
        // 仅保存工厂闭合的实际Context；构造空缓存不创建Shader、布局或PSO。
        self.draw_count_program_cache = self
            .draw_count_limit
            .map(|_| super::super::draw_count::DrawCountProgramCache::new(context));
        self.diagnostics.capabilities.gpu_multi_draw_count = self.draw_count_limit.is_some();
        self.diagnostics.capabilities.multi_draw_count_max_commands =
            self.draw_count_limit.map_or(0, |v| v.get());
        if enabled && self.draw_count_limit.is_none() {
            self.diagnostics
                .capabilities
                .degradations
                .push(support.reason().message().into());
        }
    }

    pub(in crate::canvas_wgpu) fn plan_scene_draw_count(
        &self,
        device: &wgpu::Device,
        scene: &SceneUpdatePlan,
        lod: &SceneLodPlan,
        views: &FrameViewsPlan,
        display_style: crate::canvas_scene::CanvasDisplayStyle,
    ) -> Result<SceneDrawCountPlan, CanvasRenderError> {
        if self.draw_count_limit.is_none()
            || !views
                .views()
                .iter()
                .any(|view| view.profile != crate::canvas::RenderCanvasProfile::Cad)
        {
            return Ok(SceneDrawCountPlan::disabled());
        }
        let [edges_share_tone, has_highlight_edges] = scene.future_edge_state(self);
        if !self.lod_enabled
            && !super::needs_visibility(
                scene.mesh(self),
                views,
                display_style,
                edges_share_tone,
                has_highlight_edges,
            )
        {
            return Ok(SceneDrawCountPlan::disabled());
        }
        let source = if self.lod_enabled {
            lod.draw_count_args_lease(self).map(|lease| (lease, 0))
        } else {
            scene.draw_count_args_lease(self)
        };
        self.plan_draw_count(
            device,
            scene.mesh(self),
            source,
            lod,
            DrawCountDemand {
                views,
                display_style,
                edges_share_tone,
                has_highlight_edges,
            },
        )
    }

    pub(in crate::canvas_wgpu::scene) fn plan_recovery_draw_count(
        &self,
        device: &wgpu::Device,
        scene: &SceneResourcePlan,
        lod: &SceneLodPlan,
        views: &FrameViewsPlan,
        display_style: crate::canvas_scene::CanvasDisplayStyle,
    ) -> Result<SceneDrawCountPlan, CanvasRenderError> {
        if self.draw_count_limit.is_none()
            || !views
                .views()
                .iter()
                .any(|view| view.profile != crate::canvas::RenderCanvasProfile::Cad)
        {
            return Ok(SceneDrawCountPlan::disabled());
        }
        if !self.lod_enabled
            && !super::needs_visibility(
                scene.mesh(),
                views,
                display_style,
                scene.mesh().edges_share_tone(),
                scene.mesh().has_highlight_edges(),
            )
        {
            return Ok(SceneDrawCountPlan::disabled());
        }
        let source = if self.lod_enabled {
            lod.draw_count_args_lease(self).map(|lease| (lease, 0))
        } else {
            scene.draw_count_args_lease()
        };
        self.plan_draw_count(
            device,
            scene.mesh(),
            source,
            lod,
            DrawCountDemand {
                views,
                display_style,
                edges_share_tone: scene.mesh().edges_share_tone(),
                has_highlight_edges: scene.mesh().has_highlight_edges(),
            },
        )
    }

    fn plan_draw_count(
        &self,
        device: &wgpu::Device,
        mesh: &SceneMesh,
        source: Option<(&ResourceLease, u64)>,
        lod: &SceneLodPlan,
        demand: DrawCountDemand<'_>,
    ) -> Result<SceneDrawCountPlan, CanvasRenderError> {
        let Some(maximum) = self.draw_count_limit else {
            return Ok(SceneDrawCountPlan::disabled());
        };
        if !demand.has_indirect_views()
            || mesh.instances.is_empty()
            || (self.lod_enabled
                && lod.graph_state() == crate::production::MeshLodGraphState::Disabled)
        {
            return Ok(SceneDrawCountPlan::disabled());
        }
        let (kind, runs, bins, budget, current) = if self.lod_enabled {
            (
                DrawCountSourceKind::Lod,
                &mesh.indirect_runs.lod,
                mesh.lod.bins.len(),
                &self.lod_budget,
                self.lod.as_ref().and_then(|v| v.draw_count()),
            )
        } else {
            (
                DrawCountSourceKind::Visible,
                &mesh.indirect_runs.visible,
                mesh.base_bins.len(),
                &self.visibility_budget,
                self.visibility
                    .as_ref()
                    .and_then(|v| v.scene.as_ref())
                    .and_then(|v| v.draw_count()),
            )
        };
        let current = current.filter(|count| {
            source.is_some_and(|(lease, _)| count.source_args_lease().same_allocation(lease))
        });
        use super::super::draw_count::DrawCountRoute as Route;
        let route_flags = if let Some(count) = current {
            [Route::Surface, Route::WireframeSurface, Route::Edges]
                .map(|route| count.catalog().route_has_packed(route))
        } else {
            super::super::draw_count::inspect_actual_routes(runs)
        };
        let active = demand.active(mesh, lod, self.lod_enabled, route_flags);
        if !active.iter().any(|v| *v) {
            return Ok(SceneDrawCountPlan::disabled());
        }
        let (source, depth_bytes) = source.ok_or(CanvasRenderError::InvalidSceneInstance {
            object_id: "__xor_draw_count".into(),
            reason: "活跃压缩必须具有同版producer Args凭证",
        })?;
        if let Some(count) = current {
            check_live(budget)?;
            // 只有实际配对source未变才借原冷目录；所有active view随后仍重编码GPU Count。
            let graph = if graph::matches_current(
                self.graph.draw_count_layout(),
                kind,
                source,
                count,
                &active,
            ) {
                self.graph.draw_count_layout().clone()
            } else {
                graph::layout(
                    kind,
                    source,
                    count.catalog(),
                    count.layout(),
                    count.buffer_sizes(),
                    count.leases(),
                    &active,
                )
            };
            return Ok(SceneDrawCountPlan {
                replacement: None,
                source_kind: Some(kind),
                source_lease: Some(source.clone()),
                active_views: active,
                graph,
            });
        }
        let bins = u32::try_from(bins).map_err(|_| invalid_source())?;
        let Some(mut replacement) =
            AdmittedDrawCountPlan::new(&device.limits(), kind, runs, bins, maximum.get(), budget)?
        else {
            return Ok(SceneDrawCountPlan::disabled());
        };
        // 压缩只遍历三角形与边线前缀。物理 Buffer 的完整长度还包括本版分簇预写尾区。
        // 由同一目录给出准确长度，禁止将配对检查放宽成只校验下限。
        replacement.layout.source_args_bytes = replacement
            .layout
            .source_args_bytes
            .checked_add(depth_bytes)
            .ok_or_else(invalid_source)?;
        replacement.layout.source_depth_bytes = depth_bytes;
        if source.bytes() != replacement.layout.source_args_bytes {
            return Err(invalid_source());
        }
        let graph = graph::layout(
            kind,
            source,
            &replacement.catalog,
            &replacement.layout,
            replacement.layout.sizes,
            &replacement.leases,
            &active,
        );
        Ok(SceneDrawCountPlan {
            replacement: Some(replacement),
            source_kind: Some(kind),
            source_lease: Some(source.clone()),
            active_views: active,
            graph,
        })
    }
}

fn check_live(budget: &ResourceBudget) -> Result<(), CanvasRenderError> {
    budget
        .reserve(0)
        .map(|_| ())
        .map_err(|_| CanvasRenderError::GpuResourceBudgetExceeded {
            resource: "GPU绘制压缩所在原全部存活Buffer账本",
            requested_bytes: 0,
            reserved_bytes: budget.used_bytes(),
            max_bytes: budget.limit_bytes(),
        })
}

fn invalid_source() -> CanvasRenderError {
    CanvasRenderError::InvalidSceneInstance {
        object_id: "__xor_draw_count".into(),
        reason: "压缩源必须匹配同B的实际完整Args分配",
    }
}
