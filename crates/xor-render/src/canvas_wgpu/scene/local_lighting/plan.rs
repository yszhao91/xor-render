//! 灯表与全部视口的失败前预检，不提交对象或GPU资源。
use super::super::{
    SceneRenderer,
    light_clusters::{ClusterPlan, DepthParams, PARAM_BYTES, ValidatedClusterParams},
    light_tables::LightTable,
};
use super::{LightFramePlan, LightPlanningBase};
use crate::{
    canvas_scene::CanvasSceneSnapshot,
    canvas_wgpu::{CanvasRenderError, views::FrameViewsPlan},
};
impl SceneRenderer {
    /// 常规入口保持原refresh合同；恢复显式选择无旧行/目录的基线。
    pub(in crate::canvas_wgpu) fn plan_light_frame(
        &self,
        device: &wgpu::Device,
        scene: &CanvasSceneSnapshot,
        views: &FrameViewsPlan,
        refresh: bool,
    ) -> Result<LightFramePlan, CanvasRenderError> {
        self.plan_light_frame_with_base(
            device,
            scene,
            views,
            LightPlanningBase::Current { refresh },
        )
    }

    /// 恢复先描述全部新资源并一次准入，之后reset不能再次reserve或借用旧容量。
    pub(in crate::canvas_wgpu) fn plan_light_frame_with_base(
        &self,
        device: &wgpu::Device,
        scene: &CanvasSceneSnapshot,
        frame_views: &FrameViewsPlan,
        base: LightPlanningBase,
    ) -> Result<LightFramePlan, CanvasRenderError> {
        self.plan_light_frame_with_policy(device, scene, frame_views, base, true)
    }

    /// 程序预算不足时重建原完整路径；旧候选必须先Drop，避免把两套未来票据叠加收费。
    pub(in crate::canvas_wgpu) fn plan_light_frame_with_policy(
        &self,
        device: &wgpu::Device,
        scene: &CanvasSceneSnapshot,
        frame_views: &FrameViewsPlan,
        base: LightPlanningBase,
        directory_enabled: bool,
    ) -> Result<LightFramePlan, CanvasRenderError> {
        let limits = device.limits();
        let table = match base {
            LightPlanningBase::Current { refresh } => refresh
                .then(|| {
                    super::super::light_tables::local_lights(scene)
                        .and_then(|rows| self.local_lighting.table.plan(device, rows))
                })
                .transpose()?,
            LightPlanningBase::AuthoritativeRebuild => Some(LightTable::plan_initial(
                &limits,
                super::super::light_tables::local_lights(scene)?,
            )?),
        };
        let count = table
            .as_ref()
            .map_or(self.local_lighting.table.rows.len(), |p| p.rows.len());
        if count > 4 && self.local_lighting.compute.is_none() {
            return Err(CanvasRenderError::InvalidSceneLight {
                reason: "当前设备/配置仅支持四灯Uniform，拒绝截断",
            });
        }
        let mut views = Vec::new();
        let mut params = Vec::new();
        let mut depths = Vec::new();
        let mut worst_case_writes = 0_u64;
        let table_reallocated = table
            .as_ref()
            .is_some_and(|p| p.capacity != base.table_capacity(self.local_lighting.table.capacity));
        let allocation_bytes =
            base.allocation_bytes(self.local_lighting.table.capacity, table.as_ref())?;
        let light_capacity = table
            .as_ref()
            .map_or(self.local_lighting.table.capacity, |p| p.capacity);
        if count > 4 {
            for view in frame_views.views() {
                let camera = view.raster_camera();
                let projection = super::super::view_params::columns(camera.view_projection());
                let plan = ClusterPlan::new_depth(
                    &limits,
                    view.rect.width,
                    view.rect.height,
                    count as u32,
                    u64::MAX, // 单视口检查设备范围，整帧全部活版本在末尾一次准入。
                    self.config.gpu_local_light_depth,
                )
                .map_err(|error| CanvasRenderError::InvalidSceneLight {
                    reason: match error {
                        super::super::light_clusters::ClusterError::WorkBudget => {
                            debug_assert_eq!(
                                super::super::light_clusters::MAX_TILE_ATOMIC_WRITES,
                                64 * 1024 * 1024
                            );
                            "局部灯最坏覆盖写入超过64M工作预算"
                        }
                        _ => "局部灯分块尺寸或容量超限",
                    },
                })?;
                worst_case_writes = worst_case_writes
                    .checked_add(plan.worst_case_writes)
                    .filter(|total| *total <= super::super::light_clusters::MAX_TILE_ATOMIC_WRITES)
                    .ok_or(CanvasRenderError::InvalidSceneLight {
                        reason: "整帧局部灯最坏覆盖写入超过64M工作预算",
                    })?;
                let depth = if self.config.gpu_local_light_depth {
                    let (eye, forward, [near, far]) = camera.light_depth_camera();
                    Some(
                        DepthParams::new(
                            eye,
                            forward,
                            near,
                            far,
                            camera.is_orthographic(),
                            plan.z_first_word,
                        )
                        .map_err(|_| {
                            CanvasRenderError::InvalidSceneLight {
                                reason: "局部灯深度相机参数无效",
                            }
                        })?,
                    )
                } else {
                    None
                };
                let validated =
                    ValidatedClusterParams::new(&limits, plan, light_capacity, projection, depth)
                        .map_err(|_| CanvasRenderError::InvalidSceneLight {
                        reason: "局部灯视图参数或实际绑定容量无效",
                    })?;
                depths.push(depth);
                params.push(validated);
                views.push(plan);
            }
        }
        let staging_bytes = checked_capacity(
            table.as_ref().map_or(0, |p| p.staging_bytes),
            (views.len() as u64).checked_mul(PARAM_BYTES + 8).ok_or(
                CanvasRenderError::InvalidSceneLight {
                    reason: "局部灯暂存容量算术溢出",
                },
            )?,
        )?;
        // 可选新目录先按完整未来收费；准入失败返回旧完整路径，不改变任何当前GPU版本。
        let (views, reused_views, reservation) = self.admit_light_directory(
            &limits,
            &views,
            allocation_bytes,
            table_reallocated,
            base,
            directory_enabled
                && self.config.gpu_local_light_directory
                && self.config.gpu_local_light_depth,
        )?;
        let params = params
            .iter()
            .zip(&views)
            .map(|(p, v)| p.with_plan(&limits, *v))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| CanvasRenderError::InvalidSceneLight {
                reason: "联合目录与实际参数容量不同版",
            })?;
        let mut plan = LightFramePlan {
            table,
            views,
            params,
            depths,
            worst_case_writes,
            reused_views,
            reservation,
            recovery_seed_pending: base.rebuilding(),
            staging_bytes,
            allocations: None,
            graph: Default::default(),
        };
        plan.allocate_tickets(self, base)?;
        Ok(plan)
    }
}

pub(super) fn checked_capacity(current: u64, bytes: u64) -> Result<u64, CanvasRenderError> {
    current
        .checked_add(bytes)
        .ok_or(CanvasRenderError::InvalidSceneLight {
            reason: "局部灯资源容量算术溢出",
        })
}
