//! 在任何资源创建前固定真实三角/唯一边地址与容量，提交消费同一范围。
use std::collections::{BTreeSet, HashMap};
use std::ops::Range;

use crate::production::{RenderMeshAsset, RenderMeshLodValidationError as Error};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::canvas_wgpu::scene) struct LodSubmeshGeometry {
    pub(in crate::canvas_wgpu::scene) triangles: Range<u32>,
    pub(in crate::canvas_wgpu::scene) edges: Range<u32>,
    pub(in crate::canvas_wgpu::scene) material_slot: u32,
}

pub(in crate::canvas_wgpu::scene) struct LodGeometrySlice {
    pub(in crate::canvas_wgpu::scene) source: RenderMeshAsset,
    pub(in crate::canvas_wgpu::scene) vertices: Range<u32>,
    pub(in crate::canvas_wgpu::scene) submeshes: Vec<LodSubmeshGeometry>,
    /// 已加未来 VB 基址，按实际 IB 顺序包含全部三角与各槽唯一边。
    pub(in crate::canvas_wgpu::scene) indices: Vec<u32>,
}

pub(in crate::canvas_wgpu::scene) struct LodGeometryPlan {
    pub(in crate::canvas_wgpu::scene) geometries: Vec<LodGeometrySlice>,
    pub(in crate::canvas_wgpu::scene) vertex_count: u32,
    pub(in crate::canvas_wgpu::scene) index_count: u32,
    pub(in crate::canvas_wgpu::scene) required_vertex_bytes: u64,
    pub(in crate::canvas_wgpu::scene) required_index_bytes: u64,
}

impl LodGeometryPlan {
    /// prefix 是同一未来 SceneMesh 已确定的 primitive/gizmo 前缀元素数，不是 bytes。
    /// 检查完整CPU逻辑几何的准备额度；实际Device单页限制由paging验证。
    /// 不声称管理驱动VRAM或所有在途旧几何。
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn new<'a>(
        meshes: impl IntoIterator<Item = &'a RenderMeshAsset>,
        prefix: [u64; 2],
        prepare_limit_bytes: u64,
    ) -> Result<Self, Error> {
        Self::new_cancellable(meshes, prefix, prepare_limit_bytes, None)
    }
    /// 原同一LOD地址计划支持任务取消，不新增几何Owner。
    pub(in crate::canvas_wgpu::scene) fn new_cancellable<'a>(
        meshes: impl IntoIterator<Item = &'a RenderMeshAsset>,
        prefix: [u64; 2],
        prepare_limit_bytes: u64,
        cancel: Option<&std::sync::atomic::AtomicBool>,
    ) -> Result<Self, Error> {
        let check = || {
            if cancel.is_some_and(|c| c.load(std::sync::atomic::Ordering::Acquire)) {
                Err(Error::InvalidMesh)
            } else {
                Ok(())
            }
        };
        let mut vertices = prefix[0];
        let mut indices = prefix[1];
        check_counts(vertices, indices, prepare_limit_bytes)?;
        let mut seen: HashMap<(&str, u64), usize> = HashMap::new();
        let mut geometries: Vec<LodGeometrySlice> = Vec::new();
        for mesh in meshes {
            check()?;
            mesh.validate().map_err(|_| Error::InvalidMesh)?;
            let identity = (mesh.key.as_str(), mesh.revision);
            if let Some(&index) = seen.get(&identity) {
                // 同 key/revision 不足以证明实际存储同源；冷计划禁止歧义别名。
                if geometries[index].source != *mesh {
                    return Err(Error::DuplicateMeshKey);
                }
                continue;
            }
            let vertex_end = checked_add(vertices, mesh.vertices.len() as u64)?;
            let triangle_end = checked_add(indices, mesh.indices.len() as u64)?;
            check_counts(vertex_end, triangle_end, prepare_limit_bytes)?;
            let base = u32::try_from(vertices).map_err(|_| Error::CapacityExceeded)?;
            let mut appended = mesh
                .indices
                .iter()
                .enumerate()
                .map(|(i, &index)| {
                    if i % 4096 == 0 {
                        check()?;
                    }
                    base.checked_add(index).ok_or(Error::CapacityOverflow)
                })
                .collect::<Result<Vec<_>, _>>()?;
            let mut submeshes = Vec::with_capacity(mesh.submeshes.len());
            for source in &mesh.submeshes {
                let start = source.index_start as usize;
                let end = start
                    .checked_add(source.index_count as usize)
                    .ok_or(Error::CapacityOverflow)?;
                let edges = if let Some(edges) = &source.edge_indices {
                    edges.to_vec()
                } else {
                    let mut unique = BTreeSet::new();
                    for (i, triangle) in mesh.indices[start..end]
                        .as_chunks::<3>()
                        .0
                        .iter()
                        .enumerate()
                    {
                        if i % 4096 == 0 {
                            check()?;
                        }
                        for (left, right) in [
                            (triangle[0], triangle[1]),
                            (triangle[1], triangle[2]),
                            (triangle[2], triangle[0]),
                        ] {
                            if left != right {
                                unique.insert((left.min(right), left.max(right)));
                            }
                        }
                    }
                    unique
                        .into_iter()
                        .flat_map(|(left, right)| [left, right])
                        .collect()
                };
                let edge_start = checked_add(indices, appended.len() as u64)?;
                let edge_end = checked_add(edge_start, edges.len() as u64)?;
                check_counts(vertex_end, edge_end, prepare_limit_bytes)?;
                for (i, index) in edges.into_iter().enumerate() {
                    if i % 4096 == 0 {
                        check()?;
                    }
                    appended.push(base.checked_add(index).ok_or(Error::CapacityOverflow)?);
                }
                let triangle_start = checked_add(indices, u64::from(source.index_start))?;
                let triangle_end = checked_add(triangle_start, u64::from(source.index_count))?;
                submeshes.push(LodSubmeshGeometry {
                    triangles: as_range(triangle_start, triangle_end)?,
                    edges: as_range(edge_start, edge_end)?,
                    material_slot: source.material_slot,
                });
            }
            let next_indices = checked_add(indices, appended.len() as u64)?;
            seen.insert(identity, geometries.len());
            geometries.push(LodGeometrySlice {
                source: mesh.clone(),
                vertices: as_range(vertices, vertex_end)?,
                submeshes,
                indices: appended,
            });
            vertices = vertex_end;
            indices = next_indices;
        }
        let [required_vertex_bytes, required_index_bytes] = bytes(vertices, indices)?;
        Ok(Self {
            geometries,
            vertex_count: vertices as u32,
            index_count: indices as u32,
            required_vertex_bytes,
            required_index_bytes,
        })
    }
}

fn checked_add(left: u64, right: u64) -> Result<u64, Error> {
    left.checked_add(right).ok_or(Error::CapacityOverflow)
}

fn as_range(start: u64, end: u64) -> Result<Range<u32>, Error> {
    Ok(u32::try_from(start).map_err(|_| Error::CapacityExceeded)?
        ..u32::try_from(end).map_err(|_| Error::CapacityExceeded)?)
}

fn bytes(vertices: u64, indices: u64) -> Result<[u64; 2], Error> {
    Ok([
        vertices
            .checked_mul(std::mem::size_of::<super::super::SceneVertex>() as u64)
            .ok_or(Error::CapacityOverflow)?,
        indices.checked_mul(4).ok_or(Error::CapacityOverflow)?,
    ])
}

fn check_counts(vertices: u64, indices: u64, prepare_limit_bytes: u64) -> Result<(), Error> {
    if vertices > u64::from(u32::MAX)
        || indices > u64::from(u32::MAX)
        || bytes(vertices, indices)?
            .iter()
            .any(|&value| value > prepare_limit_bytes)
    {
        return Err(Error::CapacityExceeded);
    }
    Ok(())
}
