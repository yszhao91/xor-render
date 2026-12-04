//! 测量仪表扰动对照只允许fresh测试选择；真实父阶段与帧计时仍完整保留。
use super::GpuFrameTimer;

impl GpuFrameTimer {
    /// 真实提交完成后的实验回读，沿原解码/覆盖合同，不制造或修改查询值。
    pub(in crate::canvas_wgpu::scene) fn test_collect_completed(&mut self, device: &wgpu::Device) {
        self.collect_ready_results(device);
    }

    /// 禁止在任何编码或回读在途时切换，避免同一测量序列的查询合同混杂。
    pub(in crate::canvas_wgpu::scene) fn test_set_environment_stage_timing(
        &mut self,
        enabled: bool,
    ) {
        assert!(self.active_slot.is_none());
        assert!(
            self.readback_slots
                .iter()
                .all(|slot| slot.mapping.is_none())
        );
        self.environment_stage_timing = enabled;
    }
}
