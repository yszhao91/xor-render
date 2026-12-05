//! 场景网格的空间变换与顶点追加热路径。

use rcmg_core::Mat4;
use rcmg_game::{Vec3, Vec4};

use crate::{production::RenderMeshAsset, Vertex};

pub(super) use crate::canvas_wgpu::object_transform;

use super::SceneVertex;

pub(super) fn append_imported_mesh(
    output_vertices: &mut Vec<SceneVertex>,
    output_indices: &mut Vec<u32>,
    mesh: &RenderMeshAsset,
    transform: Mat4,
    color: [f32; 4],
) {
    let base = output_vertices.len() as u32;
    append_imported_vertices(output_vertices, mesh, transform, color);
    output_indices.extend(mesh.indices.iter().map(|index| base + *index));
}

/// 共享LOD计划已确定IB范围，只追加顶点；保持原法线/切线变换和归一化顺序。
pub(super) fn append_imported_vertices(
    output_vertices: &mut Vec<SceneVertex>,
    mesh: &RenderMeshAsset,
    transform: Mat4,
    color: [f32; 4],
) {
    append_imported_vertices_cancellable(output_vertices, mesh, transform, color, None)
        .expect("无取消的原顶点追加");
}

/// 大来源按4096项检查同宿主取消，顶点变换/次序保持原实现。
pub(super) fn append_imported_vertices_cancellable(
    output_vertices: &mut Vec<SceneVertex>,
    mesh: &RenderMeshAsset,
    transform: Mat4,
    color: [f32; 4],
    cancel: Option<&std::sync::atomic::AtomicBool>,
) -> Result<(), crate::canvas_wgpu::CanvasRenderError> {
    crate::canvas_wgpu::scene::cpu_preparation::checkpoint(cancel)?;
    // 与原整段extend相同预留，不能让4096项取消分块触发VB容量倍增。
    output_vertices.reserve(mesh.vertices.len());
    let normal_transform = transform.inverse().transpose();
    for (chunk, vertices) in mesh.vertices.chunks(4096).enumerate() {
        crate::canvas_wgpu::scene::cpu_preparation::checkpoint(cancel)?;
        output_vertices.extend(vertices.iter().enumerate().map(|(index, vertex)| {
            SceneVertex {
                position: point(transform, vertex.position),
                normal: direction(normal_transform, vertex.normal),
                uv: vertex.uv,
                uv1: mesh
                    .uv1
                    .as_ref()
                    .map_or([0.0; 2], |uv| uv[chunk * 4096 + index]),
                color,
                tangent: tangent(transform, vertex.tangent),
            }
        }));
    }
    Ok(())
}

pub(in crate::canvas_wgpu::scene) fn append_mesh(
    output_vertices: &mut Vec<SceneVertex>,
    output_indices: &mut Vec<u32>,
    mesh: &(Vec<Vertex>, Vec<u32>),
    transform: Mat4,
    color: [f32; 4],
) {
    let base = output_vertices.len() as u32;
    let normal_transform = transform.inverse().transpose();
    output_vertices.extend(mesh.0.iter().map(|vertex| SceneVertex {
        position: point(transform, vertex.position),
        normal: direction(normal_transform, vertex.normal),
        uv: vertex.uv,
        uv1: [0.0; 2],
        color,
        tangent: tangent(transform, vertex.tangent),
    }));
    output_indices.extend(mesh.1.iter().map(|index| base + *index));
}

/// 原始业务颜色不烘焙编辑选中倍率；逐view Shader按交互政策组合颜色。
pub(in crate::canvas_wgpu::scene) fn business_tint() -> [f32; 4] {
    [1.0; 4]
}

fn point(transform: Mat4, value: [f32; 3]) -> [f32; 3] {
    let value = transform * Vec4::new(value[0], value[1], value[2], 1.0);
    [value.x, value.y, value.z]
}

fn direction(transform: Mat4, value: [f32; 3]) -> [f32; 3] {
    let value = transform * Vec4::new(value[0], value[1], value[2], 0.0);
    let normalized = Vec3::new(value.x, value.y, value.z).normalize_or_zero();
    [normalized.x, normalized.y, normalized.z]
}

fn tangent(transform: Mat4, value: [f32; 4]) -> [f32; 4] {
    let direction = direction(transform, [value[0], value[1], value[2]]);
    [direction[0], direction[1], direction[2], value[3]]
}

pub(super) fn vec3(value: [f32; 3]) -> Vec3 {
    Vec3::new(value[0], value[1], value[2])
}
