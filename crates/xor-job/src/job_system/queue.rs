//! 队列锁只保护包装器移动，执行和用户析构均在锁外进行。
use super::{detached::DetachedState, job::Job};
use std::{collections::VecDeque, sync::Arc};
pub(super) enum JobKind {
    Legacy { id: u64, dependencies: Vec<u64> },
    Detached(Arc<DetachedState>),
}
pub(super) struct JobWrapper {
    pub(super) job: Box<dyn Job>,
    pub(super) kind: JobKind,
}
#[derive(Default)]
pub(super) struct WorkStealingDeque {
    jobs: VecDeque<JobWrapper>,
}
impl WorkStealingDeque {
    pub(super) fn push(&mut self, job: JobWrapper) {
        self.jobs.push_back(job);
    }
    // 尚未就绪的依赖放到另一端，单工作线程也能先执行其前置任务。
    pub(super) fn defer(&mut self, job: JobWrapper) {
        self.jobs.push_front(job);
    }
    pub(super) fn pop(&mut self) -> Option<JobWrapper> {
        self.jobs.pop_back()
    }
    pub(super) fn steal(&mut self) -> Option<JobWrapper> {
        self.jobs.pop_front()
    }
    pub(super) fn len(&self) -> usize {
        self.jobs.len()
    }
    pub(super) fn is_empty(&self) -> bool {
        self.jobs.is_empty()
    }
}
