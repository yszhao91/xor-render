//! 非Clone命令封套只能由同Context编码器finish产生。
use super::participant::Registration;
use crate::GpuContext;
use std::sync::Arc;

/// 同次工厂Context的命令与参与者；Drop取消候选，不发布previous。
/// 不提供裸CommandBuffer/from_parts入口；封套只保证可信宿主的来源协议。
pub struct GpuFrameCommands {
    pub(super) context: Arc<GpuContext>,
    pub(super) command: wgpu::CommandBuffer,
    pub(super) participants: Vec<Registration>,
}
