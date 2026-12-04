//! 槽位只在当前渲染器命名域有效；删除复用必须改变代次，不能串到新对象。

use super::{ObjectMeta, ObjectRef};
use crate::canvas_wgpu::CanvasRenderError;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

static NEXT_SCOPE: AtomicU32 = AtomicU32::new(1);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(in crate::canvas_wgpu::scene) enum ObjectKey {
    Object(Arc<str>),
    Gizmo(Arc<str>),
}

#[derive(Clone)]
pub(super) struct ObjectSlots {
    pub(super) keys: HashMap<ObjectKey, ObjectRef>,
    pub(super) metadata: Vec<ObjectMeta>,
    free: Vec<u32>,
    scope: u32,
}

impl Default for ObjectSlots {
    fn default() -> Self {
        Self::empty_with_scope(allocate_scope(&NEXT_SCOPE).expect("临时 GPU 命名域已耗尽"))
    }
}

/// 恢复事务最后才取号；生产静态与 CPU 合同的局部计数器共用同一 checked 操作。
pub(super) fn allocate_scope(counter: &AtomicU32) -> Result<u32, CanvasRenderError> {
    counter
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |scope| {
            if scope == 0 {
                None
            } else {
                scope.checked_add(1)
            }
        })
        .map_err(|_| CanvasRenderError::SceneIdentityScopeExhausted)
}

impl ObjectSlots {
    pub(super) fn empty_unbound() -> Self {
        Self::empty_with_scope(0)
    }

    pub(super) fn empty_with_scope(scope: u32) -> Self {
        Self {
            keys: HashMap::new(),
            metadata: Vec::new(),
            free: Vec::new(),
            scope,
        }
    }

    pub(super) fn scope(&self) -> u32 {
        self.scope
    }

    pub(super) fn admit_scope(&mut self) -> Result<u32, CanvasRenderError> {
        self.admit_scope_from(&NEXT_SCOPE)
    }

    pub(super) fn admit_scope_from(
        &mut self,
        counter: &AtomicU32,
    ) -> Result<u32, CanvasRenderError> {
        if self.scope != 0 {
            return Ok(self.scope);
        }
        let scope = allocate_scope(counter)?;
        self.stamp_scope(scope);
        Ok(scope)
    }

    /// 无分配地修正 CPU 身份镜像；表计划里的副本由 GpuScenePlan 同期 stamp。
    pub(super) fn stamp_scope(&mut self, scope: u32) {
        assert_ne!(scope, 0, "获准身份域不能为零");
        self.scope = scope;
        for reference in self.keys.values_mut() {
            reference.scope = scope;
        }
        for meta in &mut self.metadata {
            meta.scope = scope;
        }
    }

    pub(super) fn synchronize(&mut self, keys: Vec<ObjectKey>) -> Result<(), CanvasRenderError> {
        let live: HashSet<_> = keys.iter().collect();
        let mut removed = self
            .keys
            .iter()
            .filter(|(key, _)| !live.contains(key))
            .map(|(key, id)| (key.clone(), *id))
            .collect::<Vec<_>>();
        removed.sort_unstable_by_key(|(_, id)| id.slot);
        for (key, id) in removed {
            self.keys.remove(&key);
            let meta = &mut self.metadata[id.slot as usize];
            meta.alive = 0;
            meta.reserved = 0;
            meta.layer_data = [0; 4];
            meta.coverage_seed = [0; 4];
            // 耗尽的代次永不回绕；退休槽位不再进入空闲列表。
            if let Some(generation) = meta.generation.checked_add(1) {
                meta.generation = generation;
                self.free.push(id.slot);
            }
        }
        for key in keys {
            if self.keys.contains_key(&key) {
                continue;
            }
            let slot = if let Some(slot) = self.free.pop() {
                slot
            } else {
                let slot = u32::try_from(self.metadata.len()).map_err(|_| {
                    CanvasRenderError::InvalidSceneInstance {
                        object_id: "__gpu_scene".into(),
                        reason: "GPU 对象槽位超过 u32 身份空间",
                    }
                })?;
                self.metadata.push(ObjectMeta {
                    generation: 1,
                    alive: 0,
                    scope: self.scope,
                    reserved: 0,
                    layer_data: [0; 4],
                    coverage_seed: [0; 4],
                });
                slot
            };
            let meta = &mut self.metadata[slot as usize];
            meta.alive = 1;
            meta.reserved = 0;
            meta.layer_data = [0; 4];
            meta.coverage_seed = match &key {
                ObjectKey::Object(id) => super::super::alpha_coverage::stable_seed(id),
                ObjectKey::Gizmo(_) => [0; 4],
            };
            self.keys.insert(
                key,
                ObjectRef {
                    slot,
                    generation: meta.generation,
                    scope: self.scope,
                    material_slot: 0,
                },
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod coverage_tests;
#[cfg(test)]
mod recovery_tests;
