//! 同一次模型Cook的动态源及已拼顶点绑定；只有一个indexed图权威。
use super::mesh::{RenderMeshVertex, RenderSubmesh};
use std::sync::Arc;
use xor_asset::{ModelDynamicScene, ModelMorphTarget, ModelSkinBinding};
use xor_base::{XorError, XorResult};

/// 原网格的不可变动画来源；快照复制只共享这个Arc。
#[derive(Debug, Clone, PartialEq)]
pub struct RenderMeshAnimation {
    pub source: Arc<ModelDynamicScene>,
    pub primitives: Vec<RenderPrimitiveAnimation>,
}

/// 与原submesh目录一一对应；node是同源目录index，非glTF原索引。
#[derive(Debug, Clone, PartialEq)]
pub struct RenderPrimitiveAnimation {
    pub vertex_start: u32,
    pub vertex_count: u32,
    pub node: u32,
    /// None是同动态图刚体；Some沿唯一八影响/正权重rest支持盒合同。
    pub skin: Option<ModelSkinBinding>,
    /// 已与展开后顶点银行配对的原序差值，缺通道为空即零。
    pub morph_targets: Vec<ModelMorphTarget>,
}

impl RenderMeshAnimation {
    /// 验证完整配对，不复制交错position数组，不接受越界权重或伪支持盒。
    pub fn validate(
        &self,
        vertices: &[RenderMeshVertex],
        indices: &[u32],
        submeshes: &[RenderSubmesh],
    ) -> XorResult<()> {
        xor_asset::validate_model_dynamic_scene(&self.source, Default::default())?;
        if self.primitives.len() != submeshes.len() {
            return Err(XorError::message("动态基元与子网格目录必须一一对应"));
        }
        let mut expected = 0u32;
        for (primitive, submesh) in self.primitives.iter().zip(submeshes) {
            let end = primitive
                .vertex_start
                .checked_add(primitive.vertex_count)
                .ok_or_else(|| XorError::message("动态顶点区间溢出"))?;
            let index_end = submesh
                .index_start
                .checked_add(submesh.index_count)
                .ok_or_else(|| XorError::message("动态索引区间溢出"))?;
            let range = indices
                .get(submesh.index_start as usize..index_end as usize)
                .ok_or_else(|| XorError::message("动态子网格索引越界"))?;
            if primitive.vertex_start != expected
                || primitive.vertex_count == 0
                || end as usize > vertices.len()
                || primitive.node as usize >= self.source.nodes.len()
                || range
                    .iter()
                    .any(|&i| i < primitive.vertex_start || i >= end)
                || submesh.volume_transform.is_some()
            {
                return Err(XorError::message(
                    "动态来源/顶点配对无效，不能借静态体积矩阵",
                ));
            }
            xor_asset::validate_model_morph_targets(
                &primitive.morph_targets,
                primitive.vertex_count as usize,
            )?;
            if !primitive.morph_targets.is_empty()
                && primitive.morph_targets.len()
                    != self.source.nodes[primitive.node as usize]
                        .morph_weights
                        .len()
            {
                return Err(XorError::message("动态基元morph与节点权重未配对"));
            }
            if let Some(skin) = &primitive.skin {
                let start = primitive.vertex_start as usize;
                xor_asset::validate_model_skin_binding_positions(
                    skin,
                    &self.source,
                    primitive.vertex_count as usize,
                    |i| vertices[start + i].position,
                )?;
            }
            expected = end;
        }
        if expected as usize != vertices.len() {
            return Err(XorError::message("动态基元未完整覆盖原顶点bank"));
        }
        Ok(())
    }

    /// 同源目录和skin银行的逻辑占用，供原冷/派生联合预算使用，不称RSS。
    pub fn working_bytes(&self) -> XorResult<u64> {
        let mut bytes = xor_asset::model_dynamic_scene_working_bytes(&self.source)?;
        bytes = bytes
            .checked_add(
                (self.primitives.len() as u64)
                    .checked_mul(std::mem::size_of::<RenderPrimitiveAnimation>() as u64)
                    .ok_or_else(|| XorError::message("动态目录计费溢出"))?,
            )
            .ok_or_else(|| XorError::message("动态目录计费溢出"))?;
        for primitive in &self.primitives {
            bytes = bytes
                .checked_add(xor_asset::model_morph_targets_working_bytes(
                    &primitive.morph_targets,
                )?)
                .ok_or_else(|| XorError::message("morph派生费用溢出"))?;
        }
        for skin in self.primitives.iter().filter_map(|p| p.skin.as_ref()) {
            bytes = bytes
                .checked_add(xor_asset::model_skin_binding_logical_bytes(skin)?)
                .ok_or_else(|| XorError::message("动态权重计费溢出"))?;
        }
        Ok(bytes)
    }
}
