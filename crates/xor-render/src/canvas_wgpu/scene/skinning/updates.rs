//! 批量纯验证后才发布派生palette；没有Queue写、时间求值或可见性冻结。
use super::{budget::invalid, pose::DerivedPose, state::PoseEntry};
use crate::{
    canvas_scene::{CanvasAnimationPoseUpdate, CanvasSceneSnapshot},
    canvas_wgpu::{CanvasRenderError, scene::SceneRenderer},
    production::RenderAssetSnapshot,
};
use std::{collections::HashSet, sync::Arc};
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn accept_animation_poses(
        &mut self,
        scene: &CanvasSceneSnapshot,
        assets: &RenderAssetSnapshot,
        object_indices: &std::collections::HashMap<String, usize>,
        updates: &[CanvasAnimationPoseUpdate<'_>],
    ) -> Result<Vec<usize>, CanvasRenderError> {
        let mut identities = HashSet::new();
        let mut needed = 0u64;
        // 借目录先作全批容量/身份门，再派生大palette；失败仍保旧pose和dirty。
        for update in updates {
            super::morph::validate_weights(update.source, update.morph_weights)?;
            if !identities.insert(update.object_id) {
                return Err(invalid("同一姿态事务重复actor"));
            }
            let index = *object_indices
                .get(update.object_id)
                .ok_or_else(|| invalid("动态姿态actor不存在"))?;
            let object = scene
                .objects
                .get(index)
                .filter(|o| o.id == update.object_id)
                .ok_or_else(|| invalid("动态姿态actor目录陈旧"))?;
            if object.mesh_asset.as_deref() != Some(update.mesh_key) {
                return Err(invalid("动态姿态mesh与实际actor不一致"));
            }
            let mesh = assets
                .meshes
                .iter()
                .find(|m| m.key == update.mesh_key && m.revision == update.mesh_revision)
                .ok_or_else(|| invalid("动态姿态mesh revision陈旧"))?;
            let animation = mesh
                .animation
                .as_ref()
                .ok_or_else(|| invalid("静态mesh不接受动态姿态"))?;
            if !Arc::ptr_eq(&animation.source, update.source) {
                return Err(invalid("动态姿态必须借同一不可变source owner"));
            }
            if update.global_transforms.len() != update.source.nodes.len()
                || update.skin_matrices.len() != update.source.skins.len()
                || update
                    .skin_matrices
                    .iter()
                    .zip(&update.source.skins)
                    .any(|(b, s)| b.len() != s.joints.len())
            {
                return Err(invalid("姿态输入完整目录未与来源配对"));
            }
            for matrix in update
                .global_transforms
                .iter()
                .chain(update.skin_matrices.iter().flatten())
            {
                super::math::narrow(*matrix)?;
            }
            if let Some(old) = self.skinning.poses.get(update.object_id).filter(|p| {
                p.mesh_key == update.mesh_key
                    && p.mesh_revision == update.mesh_revision
                    && Arc::ptr_eq(&p.pose.source, update.source)
            }) {
                if update.pose_revision < old.pose.revision {
                    return Err(invalid("动态姿态revision不能倒退"));
                }
                if update.pose_revision == old.pose.revision {
                    let incoming = update
                        .global_transforms
                        .iter()
                        .chain(update.skin_matrices.iter().flatten());
                    if incoming.zip(old.pose.palette.iter()).any(|(matrix, old)| {
                        super::math::narrow(*matrix).map_or(true, |next| {
                            next.map(|c| c.map(f32::to_bits)) != old.map(|c| c.map(f32::to_bits))
                        })
                    }) {
                        return Err(invalid("同pose revision不能替换实际GPU矩阵内容"));
                    }
                    if old
                        .pose
                        .morph_weights
                        .iter()
                        .zip(update.morph_weights)
                        .any(|(a, b)| {
                            a.iter()
                                .map(|v| v.to_bits())
                                .ne(b.iter().map(|v| v.to_bits()))
                        })
                    {
                        return Err(invalid("同pose revision不能替换morph权重"));
                    }
                    continue;
                }
            }
            let rows = update
                .skin_matrices
                .iter()
                .try_fold(update.global_transforms.len() as u64, |n, b| {
                    n.checked_add(b.len() as u64)
                })
                .ok_or_else(|| invalid("姿态工作目录溢出"))?;
            let rows = update
                .morph_weights
                .iter()
                .try_fold(rows, |n, w| n.checked_add(w.len().div_ceil(16) as u64))
                .ok_or_else(|| invalid("morph工作容量溢出"))?;
            needed = needed
                .checked_add(super::cold_budget::pose_working_bytes(rows, update.source)?)
                .ok_or_else(|| invalid("姿态批工作容量溢出"))?;
        }
        if needed > self.config.geometry_budget_bytes {
            return Err(invalid("姿态批派生工作超过原几何准备额度"));
        }
        let mut planned = Vec::new();
        planned
            .try_reserve_exact(updates.len())
            .map_err(|_| invalid("姿态批目录分配失败"))?;
        for update in updates {
            super::morph::validate_weights(update.source, update.morph_weights)?;
            if self.skinning.poses.get(update.object_id).is_some_and(|p| {
                p.mesh_key == update.mesh_key
                    && p.mesh_revision == update.mesh_revision
                    && Arc::ptr_eq(&p.pose.source, update.source)
                    && p.pose.revision == update.pose_revision
            }) {
                continue;
            }
            let pose = Arc::new(DerivedPose::update(update)?);
            if let Some(source) = self
                .mesh
                .skinning
                .by_id
                .get(update.object_id)
                .map(|i| &self.mesh.skinning.actors[*i])
                .filter(|a| {
                    a.mesh_revision == update.mesh_revision
                        && Arc::ptr_eq(&a.animation.source, update.source)
                })
            {
                super::bounds::local_bounds(source, &pose)?;
            }
            planned.push((
                object_indices[update.object_id],
                Arc::<str>::from(update.object_id),
                PoseEntry {
                    mesh_key: update.mesh_key.into(),
                    mesh_revision: update.mesh_revision,
                    pose,
                },
            ));
        }
        let indices = planned.iter().map(|(index, _, _)| *index).collect();
        for (_, id, entry) in planned {
            self.skinning.dirty.insert(id.clone());
            self.skinning.poses.insert(id, entry);
        }
        Ok(indices)
    }
}
