//! 冷几何资格只按当前完整源目录唯一项扫描，不逐株重复、不保留第二缓存。
use super::{validate_geometry, validate_object};
use crate::{
    canvas_scene::CanvasSceneObject,
    canvas_wgpu::CanvasRenderError,
    production::{RenderMeshAsset, ResolvedMeshLodChain},
};
use std::collections::HashSet;

pub(in crate::canvas_wgpu::scene) fn validate(
    object: &CanvasSceneObject,
    alpha: f32,
    storage: bool,
    mesh: Option<&RenderMeshAsset>,
    lod: Option<&ResolvedMeshLodChain>,
    checked: &mut HashSet<(String, u64)>,
) -> Result<(), CanvasRenderError> {
    if !storage {
        return Err(CanvasRenderError::InvalidSceneMaterial {
            reason: "面积AlphaHash首批要求Storage对象表；属性设备请保留HardCutoff",
        });
    }
    validate_object(object, alpha)?;
    let mesh = mesh.ok_or(CanvasRenderError::InvalidSceneMaterial {
        reason: "面积AlphaHash须使用真实静态UV0网格，不能借默认primitive替身",
    })?;
    for mesh in std::iter::once(mesh).chain(lod.into_iter().flat_map(|l| l.meshes())) {
        if checked.insert((mesh.key.clone(), mesh.revision)) {
            validate_geometry(mesh)?;
        }
    }
    Ok(())
}
