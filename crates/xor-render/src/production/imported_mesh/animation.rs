//! 原模型冷合并的唯一动态桥；不重读源，不烘skin节点或复制clip schema。
use crate::production::{RenderMeshAnimation, RenderPrimitiveAnimation};
use std::{collections::BTreeMap, sync::Arc};
use xor_asset::{ImportedMeshData as MeshData, ModelData, ModelDynamicScene, ModelImportLimits};
use xor_base::{XorError, XorResult};

pub(super) struct ImportedAnimation {
    source: Arc<ModelDynamicScene>,
    nodes: BTreeMap<u32, u32>,
    primitives: Vec<RenderPrimitiveAnimation>,
}

impl ImportedAnimation {
    pub(super) fn new(model: &ModelData) -> XorResult<Option<Self>> {
        let Some(source) = &model.dynamic_scene else {
            if model
                .meshes
                .iter()
                .any(|m| m.skin_binding.is_some() || !m.morph_targets.is_empty())
            {
                return Err(XorError::message("skin缺少同Cook indexed来源图"));
            }
            return Ok(None);
        };
        let limits = ModelImportLimits::default();
        xor_asset::validate_model_dynamic_scene(source, limits)?;
        // 同源图和权重复制、已保留bind几何及新渲染几何在克隆前联合计费。
        // 图片银行仍由原资产/角色额度共享；此处不宣称全进程RSS。
        let mut bytes = xor_asset::model_dynamic_scene_working_bytes(source)?
            .checked_mul(2)
            .ok_or_else(|| XorError::message("动态来源费用溢出"))?;
        for mesh in &model.meshes {
            let uv = (mesh.vertices.uv1.len() as u64)
                .checked_mul(8)
                .ok_or_else(|| XorError::message("动态UV费用溢出"))?;
            let index = (mesh.indices.len() as u64)
                .checked_mul(4)
                .ok_or_else(|| XorError::message("动态索引费用溢出"))?;
            let geometry = (mesh.vertices.positions.len() as u64)
                .checked_mul(48)
                .and_then(|n| n.checked_add(uv))
                .and_then(|n| n.checked_add(index))
                .ok_or_else(|| XorError::message("动态几何费用溢出"))?;
            let morph = xor_asset::model_morph_targets_working_bytes(&mesh.morph_targets)?;
            let skin = mesh
                .skin_binding
                .as_ref()
                .map(xor_asset::model_skin_binding_logical_bytes)
                .transpose()?
                .unwrap_or(0);
            bytes = bytes
                .checked_add(
                    geometry
                        .checked_add(skin)
                        .and_then(|n| n.checked_add(morph))
                        .and_then(|n| n.checked_mul(2))
                        .ok_or_else(|| XorError::message("动态派生费用溢出"))?,
                )
                .ok_or_else(|| XorError::message("动态派生费用溢出"))?;
        }
        let primitives = (model.meshes.len() as u64)
            .checked_mul(std::mem::size_of::<RenderPrimitiveAnimation>() as u64)
            .ok_or_else(|| XorError::message("动态基元费用溢出"))?;
        bytes = bytes
            .checked_add(
                (source.nodes.len() as u64)
                    .checked_mul(64)
                    .and_then(|n| n.checked_add(primitives))
                    .ok_or_else(|| XorError::message("动态目录费用溢出"))?,
            )
            .ok_or_else(|| XorError::message("动态目录费用溢出"))?;
        if bytes > limits.max_working_bytes {
            return Err(XorError::message(
                "动态来源/几何/权重联合派生超过原工作额度",
            ));
        }
        let nodes = source
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (n.source_index, i as u32))
            .collect();
        Ok(Some(Self {
            source: Arc::new(source.clone()),
            nodes,
            primitives: Vec::new(),
        }))
    }

    pub(super) fn push(
        &mut self,
        mesh: &MeshData,
        vertex_start: u32,
        vertex_count: u32,
    ) -> XorResult<()> {
        let node = mesh
            .source
            .node
            .and_then(|n| self.nodes.get(&n).copied())
            .ok_or_else(|| XorError::message("动态基元没有同源node目录映射"))?;
        if mesh.volume_transform.is_some() {
            return Err(XorError::message("动态网格不能携静态厚度矩阵"));
        }
        if let Some(skin) = &mesh.skin_binding {
            xor_asset::validate_model_skin_binding(skin, &self.source, &mesh.vertices.positions)?;
        }
        self.primitives.push(RenderPrimitiveAnimation {
            vertex_start,
            vertex_count,
            node,
            skin: mesh.skin_binding.clone(),
            morph_targets: mesh.morph_targets.clone(),
        });
        Ok(())
    }

    pub(super) fn finish(self) -> Arc<RenderMeshAnimation> {
        Arc::new(RenderMeshAnimation {
            source: self.source,
            primitives: self.primitives,
        })
    }
}
