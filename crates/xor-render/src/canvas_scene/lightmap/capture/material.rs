//! 材质沿原selected_key与父实例；作者图及真实采样源进入静态receipt。
use super::context::{allocation, error, SourceContext};
use crate::canvas_scene::{lightmap::CanvasLightmapError, CanvasSceneObject};
impl<'a> SourceContext<'a> {
    pub(super) fn material_digest<C>(
        &mut self,
        object: &CanvasSceneObject<C>,
        slot: usize,
        default: Option<&str>,
        uv1: bool,
    ) -> Result<[u8; 32], CanvasLightmapError> {
        let key = object.material.selected_key(slot, default);
        // 借源asset Arc，小表面克隆不复制图片/作者图；避免同self可变缓存借用冲突。
        let (surface, textures, revision, program) = if let Some(key) = key {
            let material = self
                .materials
                .get(key)
                .ok_or_else(|| error("静态有效材质缺失"))?;
            (
                material.surface.clone(),
                material.textures.clone(),
                material.revision,
                material.program.clone(),
            )
        } else {
            let graph = match &object.material.inline_graph {
                Some(xor_asset::MaterialGraphOverride::Graph(author)) => {
                    Some(xor_asset::CompiledMaterialProgram::from_graph(
                        xor_asset::shared_material_graph_program(author.clone())
                            .map_err(|e| error(e.to_string()))?,
                    ))
                }
                _ => None,
            };
            (
                object.material.inline_surface.clone(),
                object.material.inline_textures.clone(),
                0,
                graph,
            )
        };
        // 当前烘焙器只证明表达式图；完整原生函数不能被当成无程序的常量材质。
        let graph = program
            .as_ref()
            .map(|p| {
                p.as_graph()
                    .ok_or_else(|| error("原生材质程序尚未提供静态烘焙证明，不能按默认表面烘焙"))
            })
            .transpose()?;
        surface
            .validate()
            .and_then(|_| surface.validate_clearcoat(&textures))
            .and_then(|_| surface.validate_specular(&textures))
            .and_then(|_| surface.validate_glass(&textures))
            .and_then(|_| surface.validate_surface_layers(&textures))
            .and_then(|_| textures.validate_coordinates())
            .map_err(|e| error(e.to_string()))?;
        if !uv1
            && (textures.used_uv1()
                || graph.as_ref().is_some_and(|g| {
                    g.uses_uv1()
                        || g.instructions().iter().any(|i| {
                            matches!(i.operation,
                xor_asset::MaterialGraphOperation::Sample {slot, uv:None}
                if textures.texture_coordinate_slots()[slot.ordinal() as usize].tex_coord == 1)
                        })
                }))
        {
            return Err(error("静态材质采样需要实际缺失的UV1"));
        }
        if let Some(key) = key {
            if let Some(hash) = self.material_hashes.get(key) {
                return Ok(*hash);
            }
        }
        let authored = self.digest(&(
            key,
            revision,
            surface,
            &textures,
            graph.as_ref().map(|g| g.digest()),
            graph.as_ref().map(|g| g.author_graph().as_ref()),
        ))?;
        let mut sources = Vec::new();
        sources.try_reserve_exact(15).map_err(allocation)?;
        for name in textures.texture_keys() {
            sources.push(self.texture_digest(name)?);
        }
        let result = self.digest(&(authored, sources))?;
        if let Some(key) = key {
            self.material_hashes.insert(key.to_string(), result);
        }
        Ok(result)
    }
}
