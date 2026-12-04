//! 原SceneMesh的静态资产参考索引；不拥有作者、任务、缓存银行或选择权限。
use crate::production::{RenderMeshAsset, RenderMeshVertex};
use std::collections::HashMap;
use xor_math::spatial::BoundsIndex3;

mod build;
#[cfg(test)]
mod tests;

/// 每个粗包围盒代表源索引中连续的十六个三角形；射线命中后仍执行原三角形精确窄相。
const TRIANGLES_PER_BOUNDS: usize = 16;

#[derive(Default)]
pub(in crate::canvas_wgpu) struct ReferenceMeshes {
    entries: HashMap<String, ReferenceMesh>,
    /// 每个冷条目登记一次，后续联合预算读取不反复遍历全部BVH节点。
    entry_capacity_bytes: u64,
}

pub(in crate::canvas_wgpu) struct ReferenceMesh {
    // 只增加原载荷Arc引用；metadata用于完整身份比较，不复制顶点/索引载荷。
    source: RenderMeshAsset,
    bounds: BoundsIndex3,
    triangle_count: usize,
}

impl ReferenceMeshes {
    /// 只计本目录和索引拥有的堆容量；源顶点/索引仍归原资产银行。
    pub(in crate::canvas_wgpu::scene) fn capacity_bytes(&self) -> u64 {
        self.entries.capacity() as u64
            * (std::mem::size_of::<(String, ReferenceMesh)>() as u64 + 16)
            + self.entry_capacity_bytes
    }
}

fn source_directory_bytes(source: &RenderMeshAsset) -> u64 {
    source.key.capacity() as u64
        + source.submeshes.capacity() as u64
            * std::mem::size_of::<crate::production::RenderSubmesh>() as u64
        + source
            .submeshes
            .iter()
            .filter_map(|s| s.default_material.as_ref())
            .map(|s| s.capacity() as u64)
            .sum::<u64>()
}

impl ReferenceMesh {
    /// 稳定输入槽直借原索引/顶点；只投影本次窄相需要的三个点。
    pub(in crate::canvas_wgpu) fn triangle(&self, slot: usize) -> Option<[[f32; 3]; 3]> {
        let start = slot.checked_mul(3)?;
        let triangle = self.source.indices.get(start..start.checked_add(3)?)?;
        Some(std::array::from_fn(|i| {
            self.source.vertices[triangle[i] as usize].position
        }))
    }

    pub(in crate::canvas_wgpu) fn candidates(
        &self,
        origin: xor_math::Vec3,
        direction: xor_math::Vec3,
    ) -> Option<Vec<usize>> {
        let groups = self.bounds.query_ray_candidates(origin, direction).ok()?;
        let mut triangles = Vec::with_capacity(groups.len().saturating_mul(TRIANGLES_PER_BOUNDS));
        for group in groups {
            let start = group.checked_mul(TRIANGLES_PER_BOUNDS)?;
            let end = start
                .saturating_add(TRIANGLES_PER_BOUNDS)
                .min(self.triangle_count);
            triangles.extend(start..end);
        }
        Some(triangles)
    }
}

/// 只借原已提交索引及同次资产目录；调用方不得用desired资产冒充已绘制来源。
#[derive(Clone, Copy)]
pub(in crate::canvas_wgpu) struct ReferenceMeshQuery<'a> {
    indices: &'a ReferenceMeshes,
    sources: &'a HashMap<String, RenderMeshAsset>,
}

impl<'a> ReferenceMeshQuery<'a> {
    pub(in crate::canvas_wgpu) fn mesh(self, key: &str) -> Option<&'a ReferenceMesh> {
        let indexed = self.indices.entries.get(key)?;
        // 原PartialEq比较key/revision、所有载荷Arc及submesh合同，不能只比数字修订。
        (self.sources.get(key)? == &indexed.source).then_some(indexed)
    }
}

impl super::SceneRenderer {
    /// 只借已提交的原mesh与资产源；冷候选不得抢占成功显示态。
    pub(in crate::canvas_wgpu) fn reference_mesh_query(&self) -> ReferenceMeshQuery<'_> {
        ReferenceMeshQuery {
            indices: &self.mesh.reference_meshes,
            sources: &self.asset_meshes,
        }
    }
}

fn position(vertex: &RenderMeshVertex) -> xor_math::Vec3 {
    xor_math::Vec3::new(vertex.position[0], vertex.position[1], vertex.position[2])
}
