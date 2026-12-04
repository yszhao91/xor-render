//! 地形子绘制边界来自原validated Grid；不借可选LOD目录，不扫描/复制整个fine网格。
use super::*;
use crate::canvas_wgpu::{scene::bounds::SceneAabb, CanvasRenderError};

pub(super) fn for_submesh(
    assets: &SceneMeshAssetView<'_>,
    mesh: Option<&RenderMeshAsset>,
    submesh: usize,
    wind: bool,
    object_id: &str,
) -> Result<Option<SceneAabb>, CanvasRenderError> {
    let Some(mesh) = mesh else {
        return Ok(None);
    };
    let Some(pair) = assets.terrains.get(&mesh.key) else {
        return Ok(None);
    };
    // 当前可支持静态地形，动态/风仍保守沿原draw，不能用rest边界错删投影。
    if wind || mesh.animation.is_some() {
        return Ok(None);
    }
    let invalid = || CanvasRenderError::InvalidSceneInstance {
        object_id: object_id.into(),
        reason: "地形子绘制边界必须来自同成功网格与有效patch",
    };
    if pair.mesh_key() != mesh.key
        || pair.mesh_revision() != mesh.revision
        || pair.patches().len() != mesh.submeshes.len()
    {
        return Err(invalid());
    }
    let patch = pair.patches().get(submesh).ok_or_else(invalid)?;
    if (0..3).any(|i| {
        !patch.minimum[i].is_finite()
            || !patch.maximum[i].is_finite()
            || patch.minimum[i] > patch.maximum[i]
    }) {
        return Err(invalid());
    }
    Ok(Some(SceneAabb {
        minimum: patch.minimum,
        maximum: patch.maximum,
        occlusion_padding: None,
    }))
}
