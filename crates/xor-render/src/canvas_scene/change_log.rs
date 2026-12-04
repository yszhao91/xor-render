//! 宿主渲染投影的有界更新日志；不拥有创作文档，也不消费其他视口的事件。

use super::{CanvasInstanceUpdate, CanvasSceneEnvironmentUpdate};
#[cfg(test)]
mod environment_tests;
mod merge;
#[cfg(test)]
mod tests;
mod weather;
use std::{
    collections::VecDeque,
    sync::atomic::{AtomicU64, Ordering},
};

const CAPACITY: usize = 65_536;
static NEXT_STREAM_ID: AtomicU64 = AtomicU64::new(1);

/// 只在当前进程有效的投影身份/修订，不能持久化为对象身份。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CanvasSceneCursor {
    pub stream_id: u64,
    pub revision: u64,
}

#[derive(Debug)]
pub enum CanvasSceneLogChanges {
    Unchanged,
    /// 只有实例变化时保留既有消费合同。
    Instances(Vec<CanvasInstanceUpdate>),
    /// 实例与环境共享游标，环境增量不提升为完整对象同步。
    Incremental {
        instances: Vec<CanvasInstanceUpdate>,
        environment: Option<Box<CanvasSceneEnvironmentUpdate>>,
    },
    /// 换来源、结构变化、落后于保留边界或未来游标都要求完整重同步。
    Resync,
}

/// 宿主先提交投影当前值，再记录更新。快照和该日志必须来自同一权威投影。
/// GPU/窗口各自保留游标，不能通过全局 drain 抢走另一个窗口的变化。
#[derive(Debug)]
pub struct CanvasSceneChangeLog {
    stream_id: u64,
    revision: u64,
    retained_after_revision: u64,
    weather_error: Option<&'static str>,
    records: VecDeque<(u64, SceneRecord)>,
}

impl Default for CanvasSceneChangeLog {
    fn default() -> Self {
        Self {
            stream_id: next_stream_id(),
            revision: 0,
            retained_after_revision: 0,
            weather_error: None,
            records: VecDeque::new(),
        }
    }
}

impl CanvasSceneChangeLog {
    pub fn cursor(&self) -> CanvasSceneCursor {
        CanvasSceneCursor {
            stream_id: self.stream_id,
            revision: self.revision,
        }
    }

    /// 结构、灯光、源相机或资产语义变化后记录完整投影屏障。
    pub fn record_full(&mut self) {
        self.advance();
        self.records.clear();
        self.retained_after_revision = self.revision;
    }

    /// 位姿/选择/悬停/内联表面已写入 CPU 投影后记录局部变化；空变化不推进修订。
    pub fn record_instances(&mut self, updates: Vec<CanvasInstanceUpdate>) {
        if updates.is_empty() {
            return;
        }
        self.advance();
        for update in updates {
            if self.records.len() == CAPACITY {
                self.retained_after_revision = self.records.pop_front().unwrap().0;
            }
            self.records
                .push_back((self.revision, SceneRecord::Instance(update)));
        }
    }

    /// 权威环境已更新后记录独立增量；各窗口仍独立消费同一日志。
    pub fn record_environment(&mut self, update: CanvasSceneEnvironmentUpdate) {
        self.advance();
        if self.records.len() == CAPACITY {
            self.retained_after_revision = self.records.pop_front().unwrap().0;
        }
        self.records
            .push_back((self.revision, SceneRecord::Environment(update)));
    }

    /// 稳定帧 O(1)；变化帧只合并游标之后的记录，不扫描完整对象快照。
    pub fn changes_since(&self, cursor: CanvasSceneCursor) -> CanvasSceneLogChanges {
        if cursor.stream_id != self.stream_id
            || cursor.revision > self.revision
            || cursor.revision < self.retained_after_revision
        {
            return CanvasSceneLogChanges::Resync;
        }
        if cursor.revision == self.revision {
            return CanvasSceneLogChanges::Unchanged;
        }
        let start = self
            .records
            .partition_point(|(revision, _)| *revision <= cursor.revision);
        merge::changes(self.records.range(start..).map(|(_, record)| record))
    }

    fn advance(&mut self) {
        if self.revision == u64::MAX {
            self.stream_id = next_stream_id();
            self.records.clear();
            self.retained_after_revision = 0;
            self.revision = 0;
        }
        self.revision += 1;
    }
}

fn next_stream_id() -> u64 {
    NEXT_STREAM_ID
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
        .expect("渲染投影临时身份空间已耗尽")
}

#[derive(Debug)]
enum SceneRecord {
    Instance(CanvasInstanceUpdate),
    Environment(CanvasSceneEnvironmentUpdate),
}
