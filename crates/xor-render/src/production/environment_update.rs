//! 环境更新调度合同；工作切分不改变积分样本和材质字节布局。

/// 单个渲染器构造时固定的 HDR 更新策略。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EnvironmentUpdatePolicy {
    /// 同一可渲染帧编码完整生成；保留原路径与默认行为。
    #[default]
    Immediate,
    /// 源复制和完整积分跨帧推进，生成期间继续显示完整旧环境。
    /// 每帧最多4,194,304次原算法评估、8,388,608B环境源复制；并非毫秒保证。
    Bounded,
}
