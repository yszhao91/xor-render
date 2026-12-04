//! 浏览器没有任意本机目录监听权限；保公开错误合同，不伪造空成功监听器。
use crate::events::ResourceEvent;
use std::path::Path;
use xor_base::{XorError, XorResult};

/// 没有成功的公开构造入口；Web变更消息须由宿主提供。
pub struct FileWatcher {
    _private: (),
}

impl FileWatcher {
    pub fn new<P: AsRef<Path>>(_path: P) -> XorResult<Self> {
        Err(XorError::message(
            "浏览器不支持本机目录热重载；请由宿主提供资源变更消息",
        ))
    }

    pub fn poll_events(&self) -> Vec<ResourceEvent> {
        // new始终返回Err，safe调用者无法持有本平台的实例。
        unreachable!("浏览器FileWatcher构造已被拒绝")
    }
}
