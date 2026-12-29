//! 正常和恢复共用未来完整Scene，所有错误先于上传prepare、scope和GPU创建。
use super::super::{
    resources::SceneUpdatePlan,
    visibility::lod::{LodResourcePlan, LodViewParams},
    SceneRenderer,
};
use super::{validation, LodFrameInputs, LodSceneView, SceneLodPlan};
use crate::{canvas::RenderCanvasProfile, canvas_wgpu::CanvasRenderError};

impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn validate_lod_config(&self) -> Result<(), CanvasRenderError> {
        validation::config(self.config)
    }

    pub(in crate::canvas_wgpu) fn plan_scene_lod(
        &self,
        device: &wgpu::Device,
        scene: &SceneUpdatePlan,
        inputs: LodFrameInputs<'_>,
    ) -> Result<SceneLodPlan, CanvasRenderError> {
        self.plan_lod_resources(
            device,
            LodSceneView {
                mesh: scene.mesh(self),
                capacities: scene.capacity_view(self),
                replace: scene.catalog_changed(),
                edges_share_tone: scene.future_edges_share_tone(self),
            },
            inputs,
        )
    }

    pub(in crate::canvas_wgpu::scene) fn plan_lod_resources(
        &self,
        device: &wgpu::Device,
        future: LodSceneView<'_>,
        inputs: LodFrameInputs<'_>,
    ) -> Result<SceneLodPlan, CanvasRenderError> {
        self.validate_lod_config()?;
        let LodSceneView {
            mesh,
            capacities,
            replace,
            edges_share_tone,
        } = future;
        if !self.lod_enabled {
            return Ok(SceneLodPlan {
                replacement: None,
                terrain_required: false,
                params: Vec::new(),
                history_views: None,
                staging_bytes: 0,
            });
        }
        validation::inputs(&device.limits(), capacities, mesh.instances.len())?;
        let replacement = (replace || self.lod.is_none())
            .then(|| {
                LodResourcePlan::new_with_mode(
                    &device.limits(),
                    mesh.lod.input(&mesh.page_extents),
                    &self.lod_budget,
                    self.indirect_index_mode,
                )?
                .with_terrain(&device.limits(), &mesh.terrain, &self.lod_budget)
            })
            .transpose()?;
        if let Some(current) = self.lod.as_ref().filter(|_| replacement.is_none()) {
            assert_eq!(
                current.index_mode(),
                self.indirect_index_mode,
                "LOD地址模式构造后固定"
            );
            // 生产配置在构造后固定；私有测试临时降低配置时仍保留单目录合同。
            if current.capacity_bytes > self.config.mesh_lod_budget_bytes {
                return Err(CanvasRenderError::SceneBufferCapacityExceeded {
                    resource: "GPU LOD单计划逻辑容量",
                    required_bytes: current.capacity_bytes,
                    max_bytes: self.config.mesh_lod_budget_bytes,
                });
            }
        }
        if replacement.is_none() {
            // 稳定目录也验证实际全活费用；不把旧命令/冷缓存仍存活的费用漏掉。
            self.lod_budget
                .reserve(0)
                .map_err(|error| super::super::visibility::lod::budget_error(error, 0))?;
        }
        // 全局base路线不运行Select清历史，必须用新view token阻断之后借旧粗层。
        let active: [bool; super::super::MAX_VIEWPORTS] = std::array::from_fn(|slot| {
            inputs.views.views().get(slot).is_some_and(|view| {
                !mesh.instances.is_empty()
                    && view.profile != RenderCanvasProfile::Cad
                    // 距离政策必须有真实表面consumer；混色工具边线仍独立走base来源有序路径。
                    && (edges_share_tone
                        || !view.editor_interaction()
                        || !view.visibility_distance.is_disabled())
            })
        });
        let history_views = self.lod_view_history.plan_active_views(
            inputs.views,
            replacement.is_some(),
            &active,
        )?;
        let mut params = Vec::new();
        // 有序混色边线保持base；缓存谓词为O(1)，不增加稳定帧完整实例扫描。
        if !mesh.instances.is_empty() {
            for view in inputs
                .views
                .views()
                .iter()
                .filter(|view| active[view.output_slot as usize])
            {
                let slot = view.output_slot as usize;
                let extent = [view.rect.width, view.rect.height];
                let matrix = super::super::view_params::columns(view.camera.view_projection());
                let value = if let Some(plan) = &replacement {
                    LodViewParams::new(
                        plan,
                        slot,
                        matrix,
                        extent,
                        self.config.mesh_lod_screen_error_pixels,
                    )?
                } else {
                    LodViewParams::for_current(
                        self.lod.as_ref().expect("LOD安装目录"),
                        slot,
                        matrix,
                        extent,
                        self.config.mesh_lod_screen_error_pixels,
                    )?
                };
                params.push((
                    slot,
                    value
                        .with_cull_mask(view.cull_mask)
                        .with_temporal_aa(view.temporal_aa)
                        .with_visibility_distance(*view)
                        .with_interactions(view.editor_interaction())
                        .with_terrain_precision(view.requested_auxiliary_outputs.object_id)
                        .with_spatial(self.diagnostics.capabilities.gpu_spatial_visibility)
                        .with_history(history_views.for_view(slot)),
                ));
            }
        }
        // 每224B复制独立保留8B对齐余量；mapped目录不占FrameUploads暂存。
        let staging_bytes =
            params.len() as u64 * 232 + replacement.as_ref().map_or(0, |p| p.staging_bytes);
        Ok(SceneLodPlan {
            terrain_required: !params.is_empty() && !mesh.terrain.rows.is_empty(),
            replacement,
            params,
            history_views: Some(history_views),
            staging_bytes,
        })
    }
}
