//! CPU只验证浏览器使用的同一交接正文；不以此冒充实际WebGPU完成验收。
use super::local::pair;
use std::{
    cell::Cell,
    future::Future,
    pin::Pin,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    task::{Context, Poll, Wake, Waker},
};

struct Retained(Rc<Cell<usize>>);
impl Drop for Retained {
    fn drop(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}

#[derive(Default)]
struct Notifications(AtomicUsize);
impl Wake for Notifications {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

fn poll(
    future: Pin<&mut impl Future<Output = ()>>,
    notifications: &Arc<Notifications>,
) -> Poll<()> {
    let waker = Waker::from(notifications.clone());
    future.poll(&mut Context::from_waker(&waker))
}

fn candidate(completed: Rc<Cell<usize>>, dropped: Rc<Cell<usize>>) -> impl FnOnce() + 'static {
    let owner = Retained(dropped);
    move || {
        completed.set(completed.get() + 1);
        drop(owner);
    }
}

#[test]
fn pending_keeps_non_send_owner_and_actual_signal_completes_once() {
    let completed = Rc::new(Cell::new(0));
    let dropped = Rc::new(Cell::new(0));
    let notifications = Arc::new(Notifications::default());
    let (signal, completion) = pair(candidate(completed.clone(), dropped.clone()));
    let mut completion = std::pin::pin!(completion);
    assert!(poll(completion.as_mut(), &notifications).is_pending());
    assert_eq!((completed.get(), dropped.get()), (0, 0));
    // 只有信号可以送过Send边界，实际Rc所有者没有离开本线程。
    #[cfg(not(target_arch = "wasm32"))]
    std::thread::spawn(signal).join().unwrap();
    #[cfg(target_arch = "wasm32")]
    signal();
    assert_eq!((completed.get(), dropped.get()), (0, 0));
    assert!(notifications.0.load(Ordering::SeqCst) > 0);
    assert!(poll(completion.as_mut(), &notifications).is_ready());
    assert_eq!((completed.get(), dropped.get()), (1, 1));
}

#[test]
fn dropped_unsubmitted_signal_releases_without_claiming_completion() {
    let completed = Rc::new(Cell::new(0));
    let dropped = Rc::new(Cell::new(0));
    let notifications = Arc::new(Notifications::default());
    let (signal, completion) = pair(candidate(completed.clone(), dropped.clone()));
    let mut completion = std::pin::pin!(completion);
    assert!(poll(completion.as_mut(), &notifications).is_pending());
    drop(signal);
    assert_eq!((completed.get(), dropped.get()), (0, 0));
    assert!(notifications.0.load(Ordering::SeqCst) > 0);
    assert!(poll(completion.as_mut(), &notifications).is_ready());
    assert_eq!((completed.get(), dropped.get()), (0, 1));
}

#[test]
fn signal_or_cancellation_before_first_microtask_is_not_lost() {
    for complete in [false, true] {
        let completed = Rc::new(Cell::new(0));
        let dropped = Rc::new(Cell::new(0));
        let notifications = Arc::new(Notifications::default());
        let (signal, completion) = pair(candidate(completed.clone(), dropped.clone()));
        if complete {
            signal();
        } else {
            drop(signal);
        }
        assert_eq!((completed.get(), dropped.get()), (0, 0));
        let mut completion = std::pin::pin!(completion);
        assert!(poll(completion.as_mut(), &notifications).is_ready());
        assert_eq!((completed.get(), dropped.get()), (usize::from(complete), 1));
    }
}
