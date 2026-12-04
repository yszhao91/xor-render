//! 共同帧编码工厂；原UI通过DerefMut继续使用wgpu编码语法。
use super::{
    GpuFrameCommands, GpuFrameParticipantSlot, GpuFrameSubmitError,
    participant::{Registration, SlotState},
    state::ParticipantOwner,
};
use crate::GpuContext;
use std::{
    any::Any,
    ops::{Deref, DerefMut},
    sync::{Arc, Mutex},
};

/// 同Context创建的帧编码器；只由工厂生成，不接受裸encoder拼装。
///
/// encoder_mut/DerefMut是可信宿主边界，调用者可以mem::replace裸encoder；
/// 因而此封套不宣称阻止恶意命令替换。原UI必须只编码，不替换/另行finish。
pub struct GpuFrameEncoder {
    context: Arc<GpuContext>,
    encoder: wgpu::CommandEncoder,
    participants: Vec<Registration>,
}
impl GpuContext {
    /// 创建由本真实Context拥有的共同帧，无参与者时仍可正常提交UI命令。
    pub fn create_frame_encoder(self: &Arc<Self>, label: Option<&str>) -> GpuFrameEncoder {
        GpuFrameEncoder {
            context: Arc::clone(self),
            encoder: self
                .device()
                .create_command_encoder(&wgpu::CommandEncoderDescriptor { label }),
            participants: Vec::new(),
        }
    }
}
impl GpuFrameEncoder {
    /// 本帧真实工厂来源；跨Context在任何参与者准备前拒绝。
    pub fn context(&self) -> &Arc<GpuContext> {
        &self.context
    }
    /// 借原encoder；可信宿主不得替换或自行finish以绕开提交协议。
    pub fn encoder_mut(&mut self) -> &mut wgpu::CommandEncoder {
        &mut self.encoder
    }
    /// 纯检查同一 owner 是否已登记，不创建槽或占用提交序号。
    /// 允许可恢复的准备阶段先返回 Pending；成功编码后仍须 claim 并安装。
    pub fn check_participant<T: Any + wgpu::WasmNotSendSync>(
        &self,
        owner: &Arc<T>,
    ) -> Result<(), GpuFrameSubmitError> {
        let identity = Arc::as_ptr(owner) as *const () as usize;
        if self
            .participants
            .iter()
            .any(|entry| entry.identity == identity)
        {
            return Err(GpuFrameSubmitError::DuplicateParticipant);
        }
        Ok(())
    }
    /// 同一活owner每帧只能登记一次；强Arc防止数据地址复用，不充当GPU身份。
    pub fn claim_participant<T: Any + wgpu::WasmNotSendSync>(
        &mut self,
        owner: &Arc<T>,
    ) -> Result<GpuFrameParticipantSlot, GpuFrameSubmitError> {
        self.check_participant(owner)?;
        let identity = Arc::as_ptr(owner) as *const () as usize;
        let ordinal = self.context.frame_state.claim()?;
        let cell = Arc::new(Mutex::new(SlotState::Empty));
        let erased: Arc<ParticipantOwner> = owner.clone();
        self.participants.push(Registration {
            owner: erased,
            identity,
            ordinal,
            cell: Arc::clone(&cell),
        });
        Ok(GpuFrameParticipantSlot {
            cell,
            ordinal,
            installed: false,
        })
    }
    /// 消费原encoder与全部slot；提交前仍会拒绝未安装slot。
    pub fn finish(self) -> GpuFrameCommands {
        GpuFrameCommands {
            context: self.context,
            command: self.encoder.finish(),
            participants: self.participants,
        }
    }
}
impl Deref for GpuFrameEncoder {
    type Target = wgpu::CommandEncoder;
    fn deref(&self) -> &Self::Target {
        &self.encoder
    }
}
impl DerefMut for GpuFrameEncoder {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.encoder_mut()
    }
}
