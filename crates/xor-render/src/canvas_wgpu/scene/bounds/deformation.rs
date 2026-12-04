//! 变形只替换原局部box并沿原树refit；没有第二世界AABB目录。
use super::*;
impl SceneBounds {
    pub(in crate::canvas_wgpu::scene) fn with_local_overrides(
        &self,
        scene: &CanvasSceneSnapshot,
        mut changes: BoundsChanges,
        entries: impl IntoIterator<Item = (usize, SceneAabb)>,
    ) -> Result<BoundsChanges, CanvasRenderError> {
        for (index, local) in entries {
            let record = self
                .records
                .get(index)
                .ok_or_else(|| super::super::skinning::budget::invalid("动态bounds来源越界"))?;
            let object = scene
                .objects
                .get(index)
                .filter(|o| o.id == record.id)
                .ok_or_else(|| {
                    super::super::skinning::budget::invalid("动态bounds来源身份不一致")
                })?;
            let local = if let Some(p) = object.wind.filter(|p| p.enabled) {
                super::super::wind::bounds::expanded(
                    local,
                    super::super::wind::recipe::WindRecipe::new(p)?,
                )?
            } else {
                local
            };
            let bound = world_bounds(Some(local), object)?;
            if let Some(write) = changes.writes.iter_mut().find(|v| v.0 == index) {
                *write = (index, pose(object), bound);
            } else {
                changes.writes.push((index, pose(object), bound));
            }
            changes.local_writes.push((index, Some(local)));
        }
        changes.writes.sort_unstable_by_key(|v| v.0);
        Ok(changes)
    }
}
