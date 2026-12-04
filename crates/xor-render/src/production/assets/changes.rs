//! 冷资产发布分类；保留两个原dirty位和完整更新优先级，不另建资产权威。
use super::RenderAssetSnapshot;
#[path = "changes/material.rs"]
mod material;
#[path = "changes/mesh.rs"]
mod mesh;
#[cfg(test)]
#[path = "changes/tests.rs"]
mod tests;

/// 目录变化只含作者描述/Arc身份；纹理字节由原TextureUpdatePlan冷验证和上传。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RenderAssetChanges {
    scene: bool,
    textures: bool,
    pub(crate) environments: bool,
}
impl RenderAssetChanges {
    pub(super) fn between(old: &RenderAssetSnapshot, next: &RenderAssetSnapshot) -> Self {
        Self {
            scene: old.terrain_grids != next.terrain_grids
                || old.lightmaps != next.lightmaps
                || !same(&old.meshes, &next.meshes, mesh::same)
                || old.mesh_lods != next.mesh_lods
                || !same(&old.materials, &next.materials, material::same)
                || !same(
                    &old.material_instances,
                    &next.material_instances,
                    material::instance_same,
                ),
            // RenderTextureMip/Asset的PartialEq只比较metadata和Arc身份，没有逐byte比较。
            textures: old.lightmaps != next.lightmaps
                || old.terrain_controls != next.terrain_controls
                || old.textures != next.textures
                || old.normal_statistics != next.normal_statistics,
            environments: old.environments != next.environments,
        }
    }

    /// 原Scene资产资格；纹理/环境-only仍沿原独立更新，不强迫重建几何。
    pub(crate) fn requires_scene_rebuild(self) -> bool {
        self.scene
    }

    /// 几何/材质/纹理变动都会影响缓存的遮挡结果；环境源本身不改变caster。
    pub(crate) fn changes_shadow_inputs(self) -> bool {
        self.scene || self.textures
    }

    /// 纹理输入与普通资产分开修订，供Alpha遮罩及采样内容失效使用。
    pub(crate) fn changes_shadow_textures(self) -> bool {
        self.textures
    }

    pub(crate) fn is_empty(self) -> bool {
        !self.scene && !self.textures && !self.environments
    }

    /// 两个原dirty位只累积；后续纹理发布不能覆盖尚未提交的完整结构更新。
    pub(crate) fn mark_pending(self, scene: &mut bool, textures: &mut bool) {
        *scene |= self.scene;
        *textures |= self.textures;
    }
}

fn same<T>(a: &[T], b: &[T], equal: impl Fn(&T, &T) -> bool) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| equal(a, b))
}
