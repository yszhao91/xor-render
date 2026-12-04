//! 一次框选请求中的共享网格局部范围；随请求销毁，不持有资产载荷。
use super::{finite, Vec3};
use crate::production::RenderMeshAsset;
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct MeshBounds<'a> {
    // 键来自当前冻结资产目录；条目数不超过本请求引用的不同网格数。
    entries: HashMap<&'a str, Option<(Vec3, Vec3)>>,
}
impl<'a> MeshBounds<'a> {
    pub fn get(&mut self, mesh: &'a RenderMeshAsset) -> Option<(Vec3, Vec3)> {
        *self.entries.entry(&mesh.key).or_insert_with(|| {
            let mut minimum = Vec3::splat(f32::INFINITY);
            let mut maximum = Vec3::splat(f32::NEG_INFINITY);
            for vertex in mesh.vertices.iter() {
                let [x, y, z] = vertex.position;
                let point = Vec3::new(x, y, z);
                if finite(point) {
                    minimum = minimum.min(point);
                    maximum = maximum.max(point);
                }
            }
            (finite(minimum) && finite(maximum)).then_some((minimum, maximum))
        })
    }
}
