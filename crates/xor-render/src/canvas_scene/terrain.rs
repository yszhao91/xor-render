//! 原Actor绑定同一heightfield；patch不是第二个对象身份或选择目标。
use crate::production::TerrainGridSettings;

/// 作者heightfield声明。source为空时使用明确flat源；JSON只负责原场景持久化。
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CanvasTerrainBinding {
    pub object_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heightfield: Option<String>,
    /// 可选原Data控制源；None完整保留原自动地表规则，域由本绑定共同拥有。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub control_map: Option<String>,
    pub size: [f32; 3],
    pub resolution: [u32; 2],
    #[serde(default)]
    pub settings: TerrainGridSettings,
}
impl CanvasTerrainBinding {
    /// 所有subdraw保留object_id；派生mesh key不作为公共对象ID。
    pub fn mesh_key(&self) -> String {
        format!("terrain:{}", self.object_id)
    }
    pub fn validate(&self) -> xor_base::XorResult<()> {
        self.settings
            .validate()
            .map_err(|e| xor_base::XorError::message(e.to_string()))?;
        if self.object_id.trim().is_empty()
            || self
                .heightfield
                .as_ref()
                .is_some_and(|key| key.trim().is_empty())
            || self
                .control_map
                .as_ref()
                .is_some_and(|key| key.trim().is_empty())
            || self.size.iter().any(|v| !v.is_finite() || *v <= 0.0)
            || self
                .resolution
                .iter()
                .any(|n| *n < 3 || *n > 4097 || !(*n - 1).is_multiple_of(self.settings.chunk_cells))
        {
            return Err(xor_base::XorError::message(
                "地形Actor/source/尺寸/整分块分辨率无效",
            ));
        }
        Ok(())
    }
}
/// 结构非法整体拒绝；缺Cook/source的保守预览属于资产准入，不能造第二Actor。
pub fn validate_terrain_directory<C>(
    scene: &super::CanvasSceneSnapshot<C>,
) -> xor_base::XorResult<()> {
    let mut ids = std::collections::HashSet::new();
    for binding in &scene.terrain_bindings {
        binding.validate()?;
        if !ids.insert(&binding.object_id) {
            return Err(xor_base::XorError::message("地形Actor目录重复"));
        }
        let object = scene
            .objects
            .iter()
            .find(|o| o.id == binding.object_id)
            .ok_or_else(|| xor_base::XorError::message("地形Actor不存在"))?;
        if object.mesh_asset.as_deref() != Some(binding.mesh_key().as_str()) {
            return Err(xor_base::XorError::message(
                "地形Actor必须引用同身份派生mesh",
            ));
        }
    }
    Ok(())
}
