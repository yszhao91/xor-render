//! 使用生产 guard/日志类型验证 CPU 拥有合同；不冒充真实 GPU 提交测试。

use super::FrameLeaseSet;
use crate::canvas_wgpu::{
    resource_budget::{ResourceBudget, ResourceLease},
    uploads::{CompletionGuard, EncodedUploads, PendingUploads},
};
use std::sync::{
    atomic::{AtomicU8, Ordering},
    Arc,
};

fn frame(copies: Vec<ResourceLease>) -> Arc<EncodedUploads> {
    Arc::new(EncodedUploads {
        state: AtomicU8::new(0),
        transfers: Vec::new(),
        _resource_leases: copies,
        _chunks: Vec::new(),
        _patch: None,
    })
}

#[test]
fn replay_owner_keeps_copy_but_does_not_inherit_original_reads() {
    let (budget, read) = ResourceBudget::with_initial(192, 64);
    let copy = budget.reserve(128).unwrap().lease(128).unwrap();
    let mut set = FrameLeaseSet::with_threshold(None, 0);
    set.retain_read(read);
    set.retain_copy(copy);
    let batch = set.take_for_finish();
    let original = frame(batch.copies);
    let reads = Arc::new(batch.reads);
    let pending = PendingUploads {
        submission: None,
        _author_programs: Default::default(),
        _environment_programs: Default::default(),
        frame: original.clone(),
        _read_resources: reads.clone(),
    };
    let old_guard = CompletionGuard {
        _author_programs: Default::default(),
        _environment_programs: Default::default(),
        frame: original.clone(),
        _dependencies: Vec::new(),
        _read_resources: reads.clone(),
    };
    let later_guard = CompletionGuard {
        _author_programs: Default::default(),
        _environment_programs: Default::default(),
        frame: frame(Vec::new()),
        _dependencies: vec![original.clone()],
        _read_resources: Arc::new(Vec::new()),
    };
    drop(original);
    drop(reads);
    drop(set);
    assert_eq!(budget.used_bytes(), 192);
    drop(pending);
    assert_eq!(budget.used_bytes(), 192); // 宿主仍持原帧读者。
    drop(old_guard);
    assert_eq!(budget.used_bytes(), 128); // 后继仅继承 Copy，原 Read 已退款。
    drop(later_guard);
    assert_eq!(budget.used_bytes(), 0);
    assert!(batch.cache.unwrap().map.is_empty()); // 空缓存始终不拥有分配。
}

#[test]
fn completion_marker_and_finish_do_not_refund_last_host_reader() {
    let (budget, read) = ResourceBudget::with_initial(64, 64);
    let external = read.clone();
    let mut set = FrameLeaseSet::with_threshold(None, 0);
    set.retain_read(read);
    let batch = set.take_for_finish();
    let original = frame(batch.copies);
    let reads = Arc::new(batch.reads);
    let pending = PendingUploads {
        submission: None,
        _author_programs: Default::default(),
        _environment_programs: Default::default(),
        frame: original.clone(),
        _read_resources: reads.clone(),
    };
    let guard = CompletionGuard {
        _author_programs: Default::default(),
        _environment_programs: Default::default(),
        frame: original.clone(),
        _dependencies: Vec::new(),
        _read_resources: reads,
    };
    original.state.store(1, Ordering::Release);
    drop(original);
    drop(pending);
    drop(set);
    drop(batch.cache);
    assert_eq!(budget.used_bytes(), 64);
    drop(guard);
    assert_eq!(budget.used_bytes(), 64);
    drop(external);
    assert_eq!(budget.used_bytes(), 0);
}
