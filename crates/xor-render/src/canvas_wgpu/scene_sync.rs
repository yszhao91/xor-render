//! 每个共享 Canvas 执行器独立消费宿主投影日志，避免稳定帧深比较/复制。

use super::WgpuCanvasRenderer;
use crate::canvas_scene::{
    CanvasDeltaError, CanvasInstanceDelta, CanvasSceneChangeLog, CanvasSceneLogChanges,
    CanvasSceneSnapshot,
};

/// 本次输入同步事实；不表示绘制或呈现已经成功。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasSceneSync {
    Unchanged,
    Full,
    Instances {
        objects: usize,
    },
    /// 同一个日志修订可同时包含实例与环境；environment=true不表示GPU已编码。
    Incremental {
        objects: usize,
        environment: bool,
    },
}

impl WgpuCanvasRenderer {
    /// 同源投影/日志的统一入口。新设备或历史缺口完整同步，其他帧只处理变化对象。
    /// 失败不推进消费游标；后续修复可重新提交。结构/权限仍由宿主事务负责。
    pub fn sync_scene(
        &mut self,
        snapshot: &CanvasSceneSnapshot,
        changes: &CanvasSceneChangeLog,
    ) -> Result<CanvasSceneSync, CanvasDeltaError> {
        // 此旧入口声明完整局部快照，不能将世界模式的旧游标用于另一坐标域。
        if self.world_source_active || self.world_frame != Default::default() {
            self.source_cursor = None;
        }
        let next = changes.cursor();
        let pending = self
            .source_cursor
            .filter(|(_, revision)| *revision == self.scene_revision)
            .map_or(CanvasSceneLogChanges::Resync, |(cursor, _)| {
                changes.changes_since(cursor)
            });
        let outcome = match pending {
            CanvasSceneLogChanges::Unchanged => CanvasSceneSync::Unchanged,
            CanvasSceneLogChanges::Resync => {
                if self
                    .source_cursor
                    .is_some_and(|(previous, _)| previous.stream_id != next.stream_id)
                {
                    self.scene.reset_identity_scope(None);
                    // 即使两个世界的快照逐字段相同，也必须提交新的 GPU 身份命名域。
                    self.scene_dirty = true;
                }
                self.replace_scene(snapshot.clone());
                CanvasSceneSync::Full
            }
            CanvasSceneLogChanges::Instances(instances) => {
                self.sync_incremental(instances, None)?
            }
            CanvasSceneLogChanges::Incremental {
                instances,
                environment,
            } => self.sync_incremental(instances, environment)?,
        };
        self.source_cursor = Some((next, self.scene_revision));
        Ok(outcome)
    }

    fn sync_incremental(
        &mut self,
        instances: Vec<crate::canvas_scene::CanvasInstanceUpdate>,
        environment: Option<Box<crate::canvas_scene::CanvasSceneEnvironmentUpdate>>,
    ) -> Result<CanvasSceneSync, CanvasDeltaError> {
        // 混合批次在任何实例变更前验证环境；后续安装不得晚失败。
        let environment = environment
            .map(|update| update.environment.validate())
            .transpose()
            .map_err(|error| CanvasDeltaError::InvalidEnvironment {
                reason: error.reason(),
            })?;
        let objects = instances.len();
        let revision = self
            .scene_revision
            .checked_add(1)
            .ok_or(CanvasDeltaError::NonSequentialRevision)?;
        if !instances.is_empty() {
            self.apply_instance_delta(&CanvasInstanceDelta {
                base_revision: self.scene_revision,
                revision,
                updates: instances,
            })?;
        }
        if let Some(environment) = environment {
            self.install_environment(environment);
            self.scene_revision = revision;
            Ok(CanvasSceneSync::Incremental {
                objects,
                environment: true,
            })
        } else {
            Ok(CanvasSceneSync::Instances { objects })
        }
    }
}
