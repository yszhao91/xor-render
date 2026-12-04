//! 渲染Pass之前的实际上传/重放跨度；不混称单个环境Copy或显存带宽。

/// 与GPU查询共同冻结的实际编码计数，环境只是其中一个预算域。
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct GpuUploadWork {
    /// 同一个renderer的上传跨度编号；GpuFrameTiming.frame_index按该编号关联。
    pub upload_index: u64,
    pub render_frame_index: u64,
    /// 成功的整帧计划；晚期拒绝的已编码Copy仍可被实际宿主提交并观测。
    pub frame_accepted: bool,
    /// 空视图跨度仍有真实Copy，但不能关联下一绘制帧并拼接计时。
    pub has_renderable_views: bool,
    /// 当前策略的ENV复制全部采用显式分类；Immediate历史重放未分类时为false。
    pub environment_copy_classified: bool,
    pub new_bytes: u64,
    pub replayed_bytes: u64,
    pub new_copy_commands: u32,
    pub replayed_copy_commands: u32,
    pub scatter_dispatches: u32,
    pub environment_source_new_bytes: u64,
    pub environment_source_replayed_bytes: u64,
    pub environment_parameters_new_bytes: u64,
    pub environment_parameters_replayed_bytes: u64,
}
