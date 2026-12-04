//! 独立分类的渲染资产目录。
use super::{RenderMeshAsset, RenderTextureAsset};
#[cfg(feature = "wgpu-backend")]
#[path = "changes.rs"]
mod changes;
/// 当前渲染帧可见的资产集合。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RenderAssetSnapshot {
    pub textures: Vec<RenderTextureAsset>,
    /// 显式来源统计配对目录；空目录完整保留旧资产语义。
    pub normal_statistics: Vec<super::RenderNormalMomentAsset>,
    /// 独立HDR照明源，不进入RGBA8材质缓存。
    pub environments: Vec<crate::production::RenderEnvironmentAsset>,
    /// 外部无方向静态GI原值源；无图为空，不借普通RGBA8或环境银行。
    pub lightmaps: Vec<crate::production::RenderLightmapAsset>,
    pub meshes: Vec<RenderMeshAsset>,
    /// 同作者heightfield派生的fine网格/LOD接缝配对，默认无目录。
    pub terrain_grids: Vec<crate::production::RenderTerrainGridAsset>,
    /// 原不可变typedReady控制载荷，独立于高程/细网格和普通材质贴图。
    pub terrain_controls: Vec<super::RenderTerrainControlAsset>,
    /// 显式作者LOD链；不改变原模型Cook格式或复制实例身份。
    pub mesh_lods: Vec<crate::production::RenderMeshLodChain>,
    pub materials: Vec<crate::production::RenderMaterialAsset>,
    pub material_instances: Vec<crate::production::RenderMaterialInstanceAsset>,
}

impl RenderAssetSnapshot {
    pub fn terrain_control(&self, key: &str) -> Option<&super::RenderTerrainControlAsset> {
        self.terrain_controls
            .iter()
            .find(|asset| asset.key() == key)
    }
    pub fn texture(&self, key: &str) -> Option<&RenderTextureAsset> {
        self.textures.iter().find(|texture| texture.key == key)
    }

    /// 只按作者key查统计；修订与内容关联在冷准入验证。
    pub fn normal_statistics(&self, key: &str) -> Option<&super::RenderNormalMomentAsset> {
        self.normal_statistics
            .iter()
            .find(|asset| asset.texture_key == key)
    }

    /// 同Ready/冷银行精确键查询；热消费不重新读取外部HDR。
    pub fn lightmap(&self, key: &str) -> Option<&crate::production::RenderLightmapAsset> {
        self.lightmaps.iter().find(|source| source.key() == key)
    }

    pub fn terrain_grid(&self, key: &str) -> Option<&crate::production::RenderTerrainGridAsset> {
        self.terrain_grids
            .iter()
            .find(|grid| grid.mesh_key() == key)
    }

    pub fn mesh(&self, key: &str) -> Option<&RenderMeshAsset> {
        self.meshes.iter().find(|mesh| mesh.key == key)
    }

    pub fn material(&self, key: &str) -> Option<&crate::production::RenderMaterialAsset> {
        self.materials.iter().find(|material| material.key == key)
    }
}

impl RenderAssetSnapshot {
    /// 冷发布时按描述与共享载荷身份分类；不比较顶点、边线或像素内容。
    #[cfg(feature = "wgpu-backend")]
    pub(crate) fn render_asset_changes(&self, next: &Self) -> changes::RenderAssetChanges {
        changes::RenderAssetChanges::between(self, next)
    }

    /// namespace/key为独立环境身份；不以普通材质纹理key查找HDR源。
    pub fn environment(
        &self,
        key: &crate::production::EnvironmentAssetKey,
    ) -> Option<&crate::production::RenderEnvironmentAsset> {
        self.environments
            .iter()
            .find(|asset| asset.asset_key() == key)
    }
}
