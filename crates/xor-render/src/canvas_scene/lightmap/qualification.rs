//! 静态接收资格逐真实子网格验证；动态/缺UV1返回原环境，不改合法源。
use super::{CanvasLightmapBinding, CanvasLightmapError, CanvasLightmapState};
use crate::production::{RenderLightmapAsset, RenderMeshAsset};
use xor_asset::LightmapBakeSourceProof;

/// current_source是原冷/变更边界同作者输入的receipt，绝非当前深度/旧相机身份。
pub fn qualify_lightmap_receiver(
    binding: &CanvasLightmapBinding,
    object_id: &str,
    asset: &RenderLightmapAsset,
    mesh: &RenderMeshAsset,
    current_source: LightmapBakeSourceProof,
) -> Result<CanvasLightmapState, CanvasLightmapError> {
    binding.validate()?;
    if asset.key() != binding.asset_key {
        return Err(CanvasLightmapError("lightmap资产key失配".into()));
    }
    let expected = CanvasLightmapBinding::from_manifest(asset.key(), asset.manifest(), object_id)?;
    if binding != &expected {
        return Err(CanvasLightmapError(
            "lightmap绑定不是同manifest receiver/proof".into(),
        ));
    }
    if binding.source_proof != current_source {
        return Ok(CanvasLightmapState::Stale);
    }
    // 静态摘要不能证明运行期skin/morph pose不变，即使初始帧静止也不能借资格。
    if mesh.animation.is_some() {
        return Ok(CanvasLightmapState::Unsupported);
    }
    let Some(uv1) = &mesh.uv1 else {
        return Ok(CanvasLightmapState::Unsupported);
    };
    if mesh.submeshes.iter().any(|s| !s.uv1_available)
        || uv1.len() != mesh.vertices.len()
        || uv1
            .iter()
            .flatten()
            .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
    {
        return Ok(CanvasLightmapState::Unsupported);
    }
    mesh.validate()
        .map_err(|e| CanvasLightmapError(e.to_string()))?;
    for triangle in mesh.indices.as_chunks::<3>().0 {
        let (a, b, c) = (
            uv1[triangle[0] as usize],
            uv1[triangle[1] as usize],
            uv1[triangle[2] as usize],
        );
        let cross = (f64::from(b[0]) - f64::from(a[0])) * (f64::from(c[1]) - f64::from(a[1]))
            - (f64::from(b[1]) - f64::from(a[1])) * (f64::from(c[0]) - f64::from(a[0]));
        if cross == 0.0 {
            return Ok(CanvasLightmapState::Unsupported);
        }
    }
    Ok(CanvasLightmapState::Ready)
}
