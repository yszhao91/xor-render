//! 缓存只有本Renderer实际程序/当前派生；完成事实与原HDR source版本分别校验。
use super::{
    batch::ScheduledSheen,
    owner::{SheenCurrent, SheenEnergy},
    programs::SheenPrograms,
};
use std::sync::Arc;

#[derive(Default)]
pub(in crate::canvas_wgpu::scene::environment) struct SheenState {
    pub(super) programs: Option<Arc<SheenPrograms>>,
    pub(super) current: Option<SheenCurrent>,
    pub(super) energy: Option<Arc<SheenEnergy>>,
    pub(super) pending_energy: Option<super::energy::EnergyCurrent>,
    pub(super) scheduled_energy: Option<super::energy::ScheduledEnergy>,
    pub(super) scheduled: Option<ScheduledSheen>,
    /// 同实际Scene声明计数；Clean不扫描材质，Delta沿原k条未来写更新。
    pub(in crate::canvas_wgpu::scene::environment) scene_draw_count: usize,
    pub(in crate::canvas_wgpu::scene::environment) frame_recipes: u32,
    pub(in crate::canvas_wgpu::scene::environment) frame_evaluations: u64,
    /// 图缓存强保原票据；裸allocation id不构成资源身份或容量owner。
    pub(in crate::canvas_wgpu::scene::environment) graph_owners:
        Vec<crate::canvas_wgpu::resource_budget::ResourceLease>,
}

impl SheenState {
    /// 环境诊断只读真实完成标志，不向父域泄露能量owner或私有票据。
    pub(in crate::canvas_wgpu::scene::environment) fn energy_ready(&self) -> bool {
        self.energy
            .as_ref()
            .is_some_and(|energy| energy.completion.is_ready())
    }
}
