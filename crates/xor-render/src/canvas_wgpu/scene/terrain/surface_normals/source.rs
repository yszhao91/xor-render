//! 来源身份只沿原配对网格；对象矩阵是原变换的派生上传值。
use crate::canvas_wgpu::CanvasRenderError;
use crate::{canvas_scene::CanvasSceneObject, production::RenderMeshAsset};
use std::sync::Arc;
/// 原地表图族同时决定细法线资源与Main/AOV程序资格；不依赖显式normal_world输出。
pub(in crate::canvas_wgpu::scene) fn requires_fine_normal(
    graph: &xor_asset::CompiledMaterialGraph,
) -> bool {
    graph.instructions().iter().any(|i| {
        i.operation.terrain_texture_slot().is_some()
            || matches!(
                i.operation,
                xor_asset::MaterialGraphOperation::TerrainWeights { .. }
            )
    })
}
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(in crate::canvas_wgpu::scene) struct NormalSourceKey {
    pub surface_version: u32,
    pub mesh: String,
    pub revision: u64,
    pub digest: [u8; 32],
    pub size: [u32; 3],
}
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(in crate::canvas_wgpu::scene) struct NormalBindingKey {
    pub source: NormalSourceKey,
    pub object: String,
    pub scene_index: usize,
}
/// 派生纹理语义版本；版本1的A=0不能复用成版本2的细高程。
pub(in crate::canvas_wgpu::scene) const SURFACE_VERSION: u32 = 2;
/// 法线、模型及extent共144B；显式记账，不将语义数据藏入矩阵padding。
pub(in crate::canvas_wgpu::scene) type SurfaceTransform = [[f32; 4]; 9];
pub(in crate::canvas_wgpu::scene) const SURFACE_UNIFORM_BYTES: u64 = 144;
/// 同原SceneInstance法线和模型TRS，全部为作者对象的派生值。
pub(in crate::canvas_wgpu::scene) fn transform(
    object: &CanvasSceneObject,
    size: [f32; 3],
) -> SurfaceTransform {
    let model = crate::canvas_wgpu::object_transform(object);
    let n = model.inverse().transpose();
    // 法线保留原线性3×3；材质世界位置另外读取完整模型TRS。
    [
        [n.x_axis.x, n.x_axis.y, n.x_axis.z, 0.],
        [n.y_axis.x, n.y_axis.y, n.y_axis.z, 0.],
        [n.z_axis.x, n.z_axis.y, n.z_axis.z, 0.],
        [0.; 4],
        model.x_axis.to_array(),
        model.y_axis.to_array(),
        model.z_axis.to_array(),
        model.w_axis.to_array(),
        [size[0], 0., size[2], 0.],
    ]
}
pub(super) fn payload(
    mesh: &RenderMeshAsset,
    dimensions: [u32; 2],
    limit: u64,
) -> Result<Arc<[u8]>, CanvasRenderError> {
    let count = u64::from(dimensions[0]) * u64::from(dimensions[1]);
    let bytes = count.checked_mul(16).ok_or_else(invalid)?;
    if dimensions.iter().any(|v| *v < 2) || mesh.vertices.len() as u64 != count || bytes > limit {
        return Err(invalid());
    }
    let mut data = Vec::new();
    data.try_reserve_exact(bytes as usize)
        .map_err(|_| invalid())?;
    for vertex in mesh.vertices.iter() {
        if vertex
            .normal
            .iter()
            .chain(vertex.position.iter())
            .any(|v| !v.is_finite())
        {
            return Err(invalid());
        }
        for value in vertex.normal.into_iter().chain([vertex.position[1]]) {
            data.extend_from_slice(&value.to_le_bytes());
        }
    }
    Ok(data.into())
}
pub(in crate::canvas_wgpu::scene) fn invalid() -> CanvasRenderError {
    CanvasRenderError::InvalidSceneMaterial {
        reason: "地形细法线来源/尺寸/变换或容量未通过实际准入",
    }
}
