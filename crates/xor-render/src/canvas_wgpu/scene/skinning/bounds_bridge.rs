//! Full冷装配与Delta k来源均使用同次已验证palette派生支持box。
use super::super::{
    SceneRenderer,
    bounds::{BoundsChanges, SceneBounds},
    mesh::SceneMesh,
};
use crate::{canvas_scene::CanvasSceneSnapshot, canvas_wgpu::CanvasRenderError};
impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn plan_skin_bounds(
        &self,
        mesh: &SceneMesh,
        scene: &CanvasSceneSnapshot,
        bounds: &SceneBounds,
        changes: BoundsChanges,
        indices: Option<&[usize]>,
    ) -> Result<BoundsChanges, CanvasRenderError> {
        let mut entries = Vec::new();
        let actors = indices.map_or_else(
            || {
                mesh.skinning
                    .actors
                    .iter()
                    .map(|a| a.as_ref())
                    .collect::<Vec<_>>()
            },
            |indices| {
                indices
                    .iter()
                    .filter_map(|i| {
                        mesh.skinning
                            .by_source
                            .get(i)
                            .map(|a| mesh.skinning.actors[*a].as_ref())
                    })
                    .collect()
            },
        );
        entries
            .try_reserve_exact(actors.len())
            .map_err(|_| super::budget::invalid("动态bounds计划分配失败"))?;
        for actor in actors {
            if indices.is_some() && !self.skinning.dirty(&actor.object_id) {
                continue;
            }
            entries.push((
                actor.scene_index,
                super::bounds::local_bounds(actor, &self.skinning.pose_for(actor))?,
            ));
        }
        bounds.with_local_overrides(scene, changes, entries)
    }
}
