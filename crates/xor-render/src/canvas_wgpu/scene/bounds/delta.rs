//! 原稀疏世界AABB计划；与HLOD派生并集分离，仍共享本次已算TRS。
use super::geometry::world_bounds_prepared;
use super::*;
impl SceneBounds {
    pub(super) fn plan_delta_impl<'a>(
        &self,
        scene: &CanvasSceneSnapshot,
        indices: impl IntoIterator<Item = &'a usize>,
        transforms: impl IntoIterator<Item = (usize, [[f32; 4]; 4])>,
    ) -> Result<Option<BoundsChanges>, CanvasRenderError> {
        let indices = indices.into_iter();
        let mut writes = Vec::with_capacity(indices.size_hint().0);
        let mut prepared = transforms.into_iter().peekable();
        for &index in indices {
            let Some(record) = self.records.get(index) else {
                return Ok(None);
            };
            let Some(object) = scene
                .objects
                .get(index)
                .filter(|object| object.id == record.id)
            else {
                return Ok(None);
            };
            if record.pose != pose(object) {
                while prepared.peek().is_some_and(|entry| entry.0 < index) {
                    prepared.next();
                }
                let bound =
                    if let Some((_, matrix)) = prepared.peek().filter(|entry| entry.0 == index) {
                        // GPU ABI 保存列向量；通过 RCMG 公共构造器恢复，不能按行转置。
                        let [x, y, z, w] = matrix.map(|column| {
                            rcmg_game::Vec4::new(column[0], column[1], column[2], column[3])
                        });
                        world_bounds_prepared(
                            record.local,
                            rcmg_core::Mat4::from_cols(x, y, z, w),
                            object,
                        )?
                    } else {
                        // 没有绘制槽的隐藏/工具对象不产生实例矩阵，保留原边界处理。
                        world_bounds(record.local, object)?
                    };
                writes.push((index, pose(object), bound));
            }
        }
        Ok(Some(BoundsChanges {
            writes,
            local_writes: Vec::new(),
            hlod: None,
        }))
    }
}
