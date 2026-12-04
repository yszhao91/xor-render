//! 私有生产间接地址合同；模式只能由真实已获准Context gate在构造时固定。
#[cfg(test)]
mod tests;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::canvas_wgpu) enum IndirectIndexMode {
    /// 每draw Uniform提供visible起点，Args.first_instance保持0。
    #[default]
    PerDrawBase,
    /// 获准first-instance设备由Args提供全局visible起点，Uniform为16B零值。
    GlobalFirstInstance,
}

impl IndirectIndexMode {
    pub(in crate::canvas_wgpu) fn global_first_instance(self) -> bool {
        self == Self::GlobalFirstInstance
    }

    /// WGSL override保留默认false；只对实际生成indirect参数的PSO设置常量。
    pub(super) fn constants(self) -> &'static [(&'static str, f64)] {
        if self.global_first_instance() {
            &[("GLOBAL_FIRST_INSTANCE", 1.0)]
        } else {
            &[]
        }
    }

    pub(in crate::canvas_wgpu::scene) fn base_offset(self, slot: u64, stride: u64) -> u32 {
        if self.global_first_instance() {
            0
        } else {
            (slot * stride) as u32
        }
    }

    /// 同一view/kind的Args紧密排列为20B；调用方已保证连续bin的所有光栅状态兼容。
    pub(in crate::canvas_wgpu::scene) fn indirect_range(
        self,
        view: usize,
        bins: std::ops::Range<u32>,
        bin_count: u32,
        edges: bool,
    ) -> Option<(u64, u32)> {
        assert!(
            self.global_first_instance(),
            "MDI必须使用global first-instance目录"
        );
        assert!(view < super::super::MAX_VIEWPORTS, "MDI视图必须已获准");
        assert!(
            bins.start <= bins.end && bins.end <= bin_count,
            "MDI范围必须为合法连续bin"
        );
        let count = bins.end - bins.start;
        if count == 0 {
            return None;
        }
        let slot = view as u64 * u64::from(bin_count) * 2
            + u64::from(bins.start)
            + u64::from(edges) * u64::from(bin_count);
        Some((slot * 20, count))
    }
}
