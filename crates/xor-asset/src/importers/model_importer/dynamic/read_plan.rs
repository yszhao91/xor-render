//! 运行包复用同一借用计划；所有primitive交叉验完才构造大型动画键Vec。
use super::*;
/// 内部保存原小图目录与借用keys，调用者不能重解释动态bank。
pub struct ModelDynamicSceneReadPlan<'a> {
    inner: wire::DynamicReadPlan<'a>,
}
/// 有界读取与完整语义检查，不复制动画键数组。
pub fn plan_model_dynamic_scene(
    bytes: &[u8],
    limits: ModelImportLimits,
) -> XorResult<ModelDynamicSceneReadPlan<'_>> {
    Ok(ModelDynamicSceneReadPlan {
        inner: wire::plan(bytes, limits)?,
    })
}
impl ModelDynamicSceneReadPlan<'_> {
    /// 借已预检节点目录返回默认权重长度，不解码或复制clip键。
    pub fn node_morph_target_count(&self, node: u32) -> Option<usize> {
        self.inner
            .scene
            .nodes
            .get(node as usize)
            .map(|node| node.morph_weights.len())
    }
    /// 仅查看已付小目录；供旧包版本门拒绝新morph来源。
    pub fn has_morph_weights(&self) -> bool {
        self.inner
            .scene
            .nodes
            .iter()
            .any(|node| !node.morph_weights.is_empty())
    }
    pub fn probe(&self) -> ModelDynamicSceneProbe {
        ModelDynamicSceneProbe {
            node_count: self.inner.scene.nodes.len() as u32,
            skin_count: self.inner.scene.skins.len() as u32,
            clip_count: self.inner.clips.len() as u32,
            decoded_bytes: self.inner.working,
        }
    }
    /// 只借用UTF-8名；单串与总字符串准入不需先clone所有clip。
    pub fn visit_clip_names(&self, mut visitor: impl FnMut(&str)) {
        for clip in &self.inner.clips {
            visitor(clip.name);
        }
    }
    /// 固定48B行与交错位置callback共同验证索引、归一权重和真实支持bounds。
    pub fn validate_skin_binding_rows(
        &self,
        skin: u32,
        vertex_count: usize,
        row: impl FnMut(usize) -> ModelSkinVertex,
        declared_bounds: &[Option<ModelJointBounds>],
        position: impl FnMut(usize) -> [f32; 3],
    ) -> XorResult<()> {
        let skin = self
            .inner
            .scene
            .skins
            .get(skin as usize)
            .ok_or_else(|| XorError::message("skin目录越界"))?;
        let actual = weights::joint_bounds_rows(vertex_count, row, position, skin.joints.len())?;
        if actual != declared_bounds {
            return Err(XorError::message("skin支持bounds与借用顶点不符"));
        }
        Ok(())
    }
    /// 完整预检后的唯一typed构造；消耗计划，不重新解析或创建第二图。
    pub fn into_scene(self) -> XorResult<ModelDynamicScene> {
        self.inner.decode()
    }
}
