// 中文注释：场景资产结构

use crate::asset_id::AssetId;
use crate::asset_ref::AssetRef;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// 场景资产元数据
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SceneMetadata {
    /// 场景名称
    pub name: String,
    /// 场景版本
    pub version: String,
    /// 创建时间
    pub created_at: String,
    /// 修改时间
    pub modified_at: String,
    /// 作者
    pub author: Option<String>,
    /// 描述
    pub description: Option<String>,
}

impl SceneMetadata {
    pub fn new(name: impl Into<String>) -> Self {
        let now = chrono::Utc::now().to_rfc3339();
        Self {
            name: name.into(),
            version: "1.0.0".to_string(),
            created_at: now.clone(),
            modified_at: now,
            author: None,
            description: None,
        }
    }
}

/// 场景实体数据
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SceneEntity {
    /// 实体ID
    pub id: AssetId,
    /// 实体名称
    pub name: String,
    /// 父实体ID
    pub parent: Option<AssetId>,
    /// 组件数据（组件类型 -> JSON值）
    pub components: HashMap<String, serde_json::Value>,
}

/// 场景资产
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SceneAsset {
    /// 元数据
    pub metadata: SceneMetadata,
    /// 实体列表
    pub entities: Vec<SceneEntity>,
    /// 嵌套场景引用
    pub nested_scenes: Vec<AssetRef<SceneAsset>>,
    /// 外部资源引用
    pub external_assets: HashMap<String, AssetId>,
}

impl SceneAsset {
    /// 创建新场景
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            metadata: SceneMetadata::new(name),
            entities: Vec::new(),
            nested_scenes: Vec::new(),
            external_assets: HashMap::new(),
        }
    }

    /// 添加实体
    pub fn add_entity(&mut self, entity: SceneEntity) {
        self.entities.push(entity);
    }

    /// 添加嵌套场景
    pub fn add_nested_scene(&mut self, scene_ref: AssetRef<SceneAsset>) {
        self.nested_scenes.push(scene_ref);
    }

    /// 添加外部资源引用
    pub fn add_external_asset(&mut self, name: impl Into<String>, id: AssetId) {
        self.external_assets.insert(name.into(), id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scene_asset_creation() {
        let scene = SceneAsset::new("TestScene");
        assert_eq!(scene.metadata.name, "TestScene");
        assert_eq!(scene.metadata.version, "1.0.0");
        assert_eq!(scene.entities.len(), 0);
    }

    #[test]
    fn test_add_entity() {
        let mut scene = SceneAsset::new("TestScene");
        let entity = SceneEntity {
            id: AssetId::new(),
            name: "Entity1".to_string(),
            parent: None,
            components: HashMap::new(),
        };
        scene.add_entity(entity);
        assert_eq!(scene.entities.len(), 1);
        assert_eq!(scene.entities[0].name, "Entity1");
    }

    #[test]
    fn test_add_nested_scene() {
        let mut scene = SceneAsset::new("ParentScene");
        let nested_ref = AssetRef::new(AssetId::new());
        scene.add_nested_scene(nested_ref);
        assert_eq!(scene.nested_scenes.len(), 1);
    }

    #[test]
    fn test_add_external_asset() {
        let mut scene = SceneAsset::new("TestScene");
        let asset_id = AssetId::new();
        scene.add_external_asset("texture", asset_id);
        assert_eq!(scene.external_assets.len(), 1);
        assert_eq!(scene.external_assets.get("texture"), Some(&asset_id));
    }
}
