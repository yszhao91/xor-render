//! 首故障有界、唤醒重入和后安装行为；不伪称实际GPU故障验收。
use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

#[test]
fn device_loss_keeps_first_reason_and_bounded_utf8_and_wakes_outside_lock() {
    let state = Arc::new(DeviceLossState::default());
    let calls = Arc::new(AtomicUsize::new(0));
    let observed = Arc::downgrade(&state);
    let count = Arc::clone(&calls);
    state.set_wakeup(Arc::new(move || {
        assert!(observed.upgrade().unwrap().snapshot().is_some());
        count.fetch_add(1, Ordering::Relaxed);
    }));
    state.record(wgpu::DeviceLostReason::Unknown, "故障".repeat(5000));
    state.record(wgpu::DeviceLostReason::Destroyed, "第二次不能覆盖".into());
    let info = state.snapshot().unwrap();
    assert_eq!(info.reason(), wgpu::DeviceLostReason::Unknown);
    assert!(info.message().len() <= 8192);
    assert!(info.message().is_char_boundary(info.message().len()));
    assert_eq!(calls.load(Ordering::Relaxed), 1);
    let late = Arc::clone(&calls);
    state.set_wakeup(Arc::new(move || {
        late.fetch_add(1, Ordering::Relaxed);
    }));
    assert_eq!(calls.load(Ordering::Relaxed), 2);
}
