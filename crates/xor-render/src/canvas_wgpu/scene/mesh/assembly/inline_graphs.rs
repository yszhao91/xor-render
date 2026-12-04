//! 同冷Scene来源预建唯一IR目录；热帧不解析作者图，不按对象重复编译。
use crate::{canvas_scene::CanvasSceneSnapshot, canvas_wgpu::CanvasRenderError};
use std::{collections::HashMap, sync::Arc};
use xor_asset::{CompiledMaterialProgram, MaterialGraphOverride};

pub(super) struct InlineGraphPrograms(HashMap<usize, Arc<CompiledMaterialProgram>>);

impl InlineGraphPrograms {
    pub(super) fn compile(scene: &CanvasSceneSnapshot) -> Result<Self, CanvasRenderError> {
        let mut output = HashMap::new();
        for object in scene.objects.iter().filter(|o| o.keeps_render_geometry()) {
            let Some(MaterialGraphOverride::Graph(author)) = &object.material.inline_graph else {
                continue;
            };
            let key = Arc::as_ptr(author) as usize;
            if let std::collections::hash_map::Entry::Vacant(entry) = output.entry(key) {
                let compiled =
                    xor_asset::shared_material_graph_program(author.clone()).map_err(|_| {
                        CanvasRenderError::InvalidSceneInstance {
                            object_id: object.id.clone(),
                            reason: "作者材质图必须满足有界拓扑、端口类型与安全采样坐标",
                        }
                    })?;
                entry.insert(CompiledMaterialProgram::from_graph(compiled));
            }
        }
        Ok(Self(output))
    }

    pub(super) fn get(
        &self,
        graph: &Option<MaterialGraphOverride>,
    ) -> Option<Arc<CompiledMaterialProgram>> {
        match graph {
            Some(MaterialGraphOverride::Graph(author)) => {
                Some(self.0[&(Arc::as_ptr(author) as usize)].clone())
            }
            _ => None,
        }
    }
}

/// 无显式UV节点的Sample仍消费真实槽坐标；neutral bank也不能伪造网格UV1。
pub(super) fn requires_uv1(material: &crate::production::ResolvedRenderMaterial) -> bool {
    material.textures.used_uv1() || material.program.as_ref().is_some_and(|program| {
        program.uses_uv1() || program.as_wgsl().is_some_and(|module| {
            material.textures.texture_coordinate_slots().iter().enumerate().any(|(slot,uv)| {
                module.reflection().default_uv_mask & (1<<slot)!=0 && uv.tex_coord==1
            })
        }) || program.as_graph().is_some_and(|graph| graph.instructions().iter().any(|instruction| {
            matches!(instruction.operation, xor_asset::MaterialGraphOperation::Sample { slot, uv: None }
                if material.textures.texture_coordinate_slots()[slot.ordinal() as usize].tex_coord==1)
        }))
    })
}
