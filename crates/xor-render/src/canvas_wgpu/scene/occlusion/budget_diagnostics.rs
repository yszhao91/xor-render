//! 观察原账号，不使用可能尚未commit的last统计推测构造额度。
impl super::OcclusionProducer {
    pub(in crate::canvas_wgpu::scene) fn budget_usage(&self) -> (u64, u64) {
        (self.budget.used_bytes(), self.budget.limit_bytes())
    }
}
