use super::{DetachedJobHandle, TrySubmitError};

/// 工作线程执行的任务；长调用之间的合作取消检查由任务自身负责。
pub trait Job: Send + 'static {
    /// 返回并释放任务载荷之后才进入独立任务终态。
    fn execute(&mut self);
    fn name(&self) -> &str {
        "unnamed"
    }
}

/// 高层服务只依赖此注入接口；工作池由应用组合入口创建。
pub trait JobExecutor: Send + Sync {
    /// 不等待调度锁，拒绝时归还同一个真实任务所有者。
    fn try_submit_detached_boxed(
        &self,
        job: Box<dyn Job>,
    ) -> Result<DetachedJobHandle, TrySubmitError<Box<dyn Job>>>;
    fn detached_capacity(&self) -> usize;
    fn is_stopping(&self) -> bool;
}
