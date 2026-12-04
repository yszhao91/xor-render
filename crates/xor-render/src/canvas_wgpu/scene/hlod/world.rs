//! 世界资格是原Scene的派生布尔目录；发布前付费，安装阶段不再失败。
use super::*;
use crate::canvas_wgpu::{CanvasRenderError, scene::SceneRenderer};
pub(in crate::canvas_wgpu) struct HlodWorldSourcePlan {
    pub(super) flags: Vec<bool>,
    _lease: ResourceLease,
}
impl SceneRenderer {
    /// 世界证明借原实际可见性额度作冷工作上限，不读取或扩大另一份配置。
    pub(in crate::canvas_wgpu) fn hlod_source_work_limit(&self) -> u64 {
        self.visibility_budget.limit_bytes()
    }
    pub(in crate::canvas_wgpu) fn plan_hlod_world_sources(
        &self,
        flags: Vec<bool>,
    ) -> Result<HlodWorldSourcePlan, CanvasRenderError> {
        let bytes = flags.capacity() as u64;
        let mut reserve = self
            .visibility_budget
            .reserve(bytes)
            .map_err(|e| owner::budget_error(e, bytes))?;
        let lease = reserve.lease(bytes).map_err(|_| owner::overflow())?;
        Ok(HlodWorldSourcePlan {
            flags,
            _lease: lease,
        })
    }
    pub(in crate::canvas_wgpu) fn install_hlod_world_sources(&mut self, plan: HlodWorldSourcePlan) {
        self.hlod.world = Some(plan);
        self.hlod.sources = None;
    }
    pub(in crate::canvas_wgpu) fn invalidate_hlod_world_sources(&mut self) {
        self.hlod.world = None;
        self.hlod.sources = None;
    }
    /// 资产换版只撤销世界证明，保留已付费的世界来源标签，禁止用局部量化源重获资格。
    pub(in crate::canvas_wgpu) fn invalidate_hlod_world_asset_sources(&mut self) {
        if let Some(world) = self.hlod.world.as_mut() {
            world.flags.fill(false);
        }
        self.hlod.sources = None;
    }
    pub(in crate::canvas_wgpu) fn hlod_world_sources_match(&self, flags: &[bool]) -> bool {
        self.hlod.world.as_ref().is_some_and(|p| p.flags == flags)
    }
}

impl HlodWorldSourcePlan {
    pub(super) fn bytes(&self) -> u64 {
        self._lease.bytes()
    }
}
