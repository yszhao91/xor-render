//! 真实 Device.destroy 的单线程、单次候选发布窗口注入；仅测试编译。
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
};

struct Pending {
    stage: &'static str,
    context: Arc<xor_gpu::GpuContext>,
    fired: Rc<Cell<bool>>,
}
thread_local! {
    static PENDING: RefCell<Option<Pending>> = const { RefCell::new(None) };
}
pub(in crate::canvas_wgpu) struct DeviceLossHook {
    fired: Rc<Cell<bool>>,
}
impl DeviceLossHook {
    pub(in crate::canvas_wgpu) fn fired(&self) -> bool {
        self.fired.get()
    }
}
impl Drop for DeviceLossHook {
    fn drop(&mut self) {
        PENDING.with(|pending| {
            let mut pending = pending.borrow_mut();
            if pending
                .as_ref()
                .is_some_and(|pending| Rc::ptr_eq(&pending.fired, &self.fired))
            {
                pending.take();
            }
        });
    }
}
pub(super) fn install(stage: &'static str, context: Arc<xor_gpu::GpuContext>) -> DeviceLossHook {
    let fired = Rc::new(Cell::new(false));
    PENDING.with(|slot| {
        let mut slot = slot.borrow_mut();
        assert!(slot.is_none(), "同线程只能安装一个失效窗口");
        *slot = Some(Pending {
            stage,
            context,
            fired: fired.clone(),
        });
    });
    DeviceLossHook { fired }
}
pub(super) fn after_scope(stage: &'static str) {
    let pending = PENDING.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.as_ref().is_some_and(|pending| pending.stage == stage) {
            slot.take()
        } else {
            None
        }
    });
    let Some(pending) = pending else {
        return;
    };
    pending.context.device().destroy();
    let deadline = web_time::Instant::now() + std::time::Duration::from_secs(2);
    while pending.context.device_loss().is_none() && web_time::Instant::now() < deadline {
        let _ = pending.context.device().poll(wgpu::PollType::Poll);
        std::thread::yield_now();
    }
    assert!(
        pending.context.device_loss().is_some(),
        "实际设备销毁必须产生真实失效回调"
    );
    pending.fired.set(true);
}
