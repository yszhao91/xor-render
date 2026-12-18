//! HDR时序抗锯齿配置；基于真实提交历史，不改变CAD精密工具视图。
/// 编辑器与运行时共享的时序抗锯齿选择。
/// 配置构造后固定；显式启用占用原附件/程序预算，未获准不得静默降级。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TemporalAaMode {
    /// 原采样、HDR与后处理路径；没有时序附件、抖动或额外Pass。
    #[default]
    Disabled,
    /// 静态与刚体Opaque/Mask的HDR历史过滤；形变需独立真实previous支持。
    Taa,
    /// 在时序合成前以本帧可见表面估算一次近场漫反射，额外需要法线和粗糙度。
    TaaSsil,
}
