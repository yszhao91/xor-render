//! 粒子prepare与真正submitted事实分开；不推测GPU完成或存活数。
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ParticleDiagnostics {
    pub emitter_count: u32,
    /// 准入容量，绝非回读存活数。
    pub capacity: u32,
    /// 各发射器本次晚绑定实际固定步之和。
    pub fixed_steps: u32,
    /// 欠账超过16步/时钟倒退会显式重置，不把超额时间冒充已推进。
    pub reset_for_backlog_or_seek: u32,
    pub reset_for_recipe: u32,
    pub spawn_overflow_dropped: u64,
    /// 实际本次input/candidate/indices/args/UB费用，原账本还含旧读者。
    pub logical_buffer_bytes: u64,
    /// CPU队列提交回执；None为从未提交，不表示GPU完成。
    pub last_submitted_sequence: Option<u64>,
}
