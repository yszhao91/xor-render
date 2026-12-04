//! panic隔离与实际所有者释放顺序；用户执行与析构不持调度锁。
use super::{
    detached::DetachedJobState,
    queue::{JobKind, JobWrapper},
};
use std::{
    panic::{catch_unwind, AssertUnwindSafe},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Mutex,
    },
};

fn protected(action: impl FnOnce()) -> bool {
    match catch_unwind(AssertUnwindSafe(action)) {
        Ok(()) => true,
        Err(payload) => {
            // 自定义panic载荷也可能在Drop时panic，不能杀掉共享worker。
            // 二次panic载荷无法可靠析构，仅此恶意异常分支保留它避免递归panic。
            if let Err(second) = catch_unwind(AssertUnwindSafe(|| drop(payload))) {
                std::mem::forget(second);
            }
            false
        }
    }
}
pub(super) fn run(
    wrapper: JobWrapper,
    completed: &Mutex<Vec<u64>>,
    outstanding: &AtomicUsize,
    stopping: bool,
) {
    let JobWrapper { mut job, kind } = wrapper;
    let cancelled = match &kind {
        JobKind::Detached(s) => stopping || s.cancel_requested(),
        JobKind::Legacy { .. } => stopping,
    };
    if let JobKind::Detached(s) = &kind {
        if !cancelled {
            s.set(DetachedJobState::Running);
        }
    }
    let executed = cancelled || protected(|| job.execute());
    // 完整释放Job及其载荷后，再发布终态/归还在途名额。
    let dropped = protected(|| drop(job));
    match kind {
        JobKind::Detached(s) => {
            s.set(if !executed || !dropped {
                DetachedJobState::Failed
            } else if cancelled {
                DetachedJobState::CancelledBeforeRun
            } else {
                DetachedJobState::Completed
            });
            drop(s);
            outstanding.fetch_sub(1, Ordering::AcqRel);
        }
        JobKind::Legacy { id, .. } if !stopping => {
            // 旧API无失败状态；执行退出后解除依赖，避免panic永远卡住wait_all。
            completed.lock().unwrap_or_else(|e| e.into_inner()).push(id);
        }
        JobKind::Legacy { .. } => {}
    }
}
