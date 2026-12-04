//! 保存GPU派生owner和稀疏姿态修订；唯一作者source仍是资产Arc。
use super::{catalog::ActorSource, pose::DerivedPose};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};
pub(super) struct PoseEntry {
    pub mesh_key: String,
    pub mesh_revision: u64,
    pub pose: Arc<DerivedPose>,
}
#[derive(Default)]
pub(in crate::canvas_wgpu::scene) struct SkinningState {
    pub(super) mirrors: HashMap<usize, bool>,
    pub(super) poses: HashMap<Arc<str>, PoseEntry>,
    pub(super) dirty: HashSet<Arc<str>>,
    pub(super) resources: Option<Arc<super::owners::SkinResources>>,
    pub(in crate::canvas_wgpu::scene) program: Option<Arc<super::program::SkinningProgram>>,
    pub(super) pending: Option<super::owners::PendingSkinWork>,
    pub(super) history: Option<super::history::SkinHistoryCandidate>,
}
impl SkinningState {
    pub(super) fn pose_for(&self, source: &ActorSource) -> Arc<DerivedPose> {
        self.poses
            .get(&source.object_id)
            .filter(|p| {
                p.mesh_key == source.mesh_key
                    && p.mesh_revision == source.mesh_revision
                    && Arc::ptr_eq(&p.pose.source, &source.animation.source)
            })
            .map_or_else(|| source.bind.clone(), |p| p.pose.clone())
    }
    pub(in crate::canvas_wgpu::scene) fn has_dirty(&self) -> bool {
        !self.dirty.is_empty()
    }
    pub(in crate::canvas_wgpu::scene) fn dirty(&self, id: &str) -> bool {
        self.dirty.contains(id)
    }
}

impl super::super::SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn skin_mirrored(
        &self,
        batch: usize,
        original: bool,
    ) -> bool {
        original ^ self.skinning.mirrors.get(&batch).copied().unwrap_or(false)
    }
}
