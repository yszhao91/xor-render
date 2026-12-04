//! 独立slot不借用encoder；同一私有cell保证一次安装与整帧取消。
use super::{GpuFrameSubmission, GpuFrameSubmitError, state::ParticipantOwner};
use crate::GpuContext;
use std::sync::{Arc, Mutex};

/// 可信渲染器的提交前准备与提交后发布。
///
/// prepare只能写私有已准入资源，不得提交Queue、创建/准入GPU资源或发布历史。
/// 所有prepare成功后由Context唯一提交；submitted只做不可失败的状态移交，
/// 不得递归提交、执行新的容量检查或创建GPU资源。
pub trait GpuFrameParticipant: wgpu::WasmNotSend {
    /// 向共同Prelude编码已付费的前帧Copy，失败必须保留原公共历史。
    fn prepare(
        &mut self,
        context: &Arc<GpuContext>,
        prelude: &mut wgpu::CommandEncoder,
    ) -> Result<(), GpuFrameSubmitError>;
    /// 仅在同Context Queue.submit返回后发布；回执不表示GPU完成或present成功。
    fn submitted(self: Box<Self>, receipt: &GpuFrameSubmission);
}

pub(super) enum SlotState {
    Empty,
    Installed(Box<dyn GpuFrameParticipant>),
    Abandoned,
    Consumed,
}
pub(super) struct Registration {
    pub owner: Arc<ParticipantOwner>,
    pub identity: usize,
    pub ordinal: u64,
    pub cell: Arc<Mutex<SlotState>>,
}

/// claim结果独立拥有私有同帧槽，不阻塞对encoder的后续可变借用。
/// 未安装便Drop会使共同帧整批拒绝；不能复制或拼装到另一帧。
pub struct GpuFrameParticipantSlot {
    pub(super) cell: Arc<Mutex<SlotState>>,
    pub(super) ordinal: u64,
    pub(super) installed: bool,
}
impl GpuFrameParticipantSlot {
    /// 同Context的单调claim序号；不是GPU资源ID或提交回执。
    pub fn ordinal(&self) -> u64 {
        self.ordinal
    }
    /// 消费槽并一次安装成功编码的参与者；私有锁不执行用户回调。
    pub fn install(mut self, participant: Box<dyn GpuFrameParticipant>) {
        let mut state = self.cell.lock().expect("私有slot安装锁不得损坏");
        assert!(matches!(*state, SlotState::Empty), "参与者slot只能安装一次");
        *state = SlotState::Installed(participant);
        self.installed = true;
    }
}
impl Drop for GpuFrameParticipantSlot {
    fn drop(&mut self) {
        if self.installed {
            return;
        }
        let Ok(mut state) = self.cell.lock() else {
            return;
        };
        if matches!(*state, SlotState::Empty) {
            *state = SlotState::Abandoned;
        }
    }
}
