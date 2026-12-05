//! 与selected_key同源的有效表面闭包；不把被覆盖inline字段变成依赖。
use super::{context::SourceContext, invalid, map_hash, CanonicalHash};
use crate::canvas_scene::{CanvasHlodError, CanvasSceneObject};
use crate::production::{RenderAlphaMode, RenderMaterialSurface, RenderMaterialTextures};

impl<'a, C: Copy + Into<f64>> SourceContext<'a, C> {
    pub(super) fn material_digest(
        &mut self,
        object: &'a CanvasSceneObject<C>,
        slot: usize,
        default: Option<&'a str>,
        uv1: bool,
    ) -> Result<[u8; 32], CanvasHlodError> {
        let requested = object.material.selected_key(slot, default);
        let (surface, textures, revision) = if let Some(key) = requested {
            let material = self
                .materials
                .get(key)
                .ok_or_else(|| invalid(key, "材质不存在或继承失败"))?;
            (&material.surface, &material.textures, material.revision)
        } else {
            (
                &object.material.inline_surface,
                &object.material.inline_textures,
                0,
            )
        };
        validate(surface, textures, &object.id, uv1)?;
        if surface.mask_coverage == xor_asset::MaterialMaskCoverage::AreaHash {
            return Err(invalid(
                &object.id,
                "面积Mask首批未证明HLOD代理覆盖轮廓，请保留原对象",
            ));
        }
        // 所有参数/采样/坐标字段由结构化序列化进入摘要，今后新增字段不会静默遗漏。
        let program = if let Some(key) = requested {
            self.materials.get(key).and_then(|m| m.program.clone())
        } else {
            match &object.material.inline_graph {
                Some(xor_asset::MaterialGraphOverride::Graph(author)) => {
                    Some(xor_asset::CompiledMaterialProgram::from_graph(
                        xor_asset::shared_material_graph_program(author.clone())
                            .map_err(|_| invalid(&object.id, "作者材质图无效"))?,
                    ))
                }
                _ => None,
            }
        };
        let graph = program
            .as_deref()
            .map(|p| {
                p.as_graph().ok_or_else(|| {
                    invalid(
                        &object.id,
                        "原生材质程序尚未证明HLOD静态代理语义，请保留原对象",
                    )
                })
            })
            .transpose()?;
        if graph.as_ref().is_some_and(|g| {
            !uv1 && (g.uses_uv1() || g.instructions().iter().any(|i| {
                matches!(i.operation, xor_asset::MaterialGraphOperation::Sample { slot, uv: None }
                if textures.texture_coordinate_slots()[slot.ordinal() as usize].tex_coord == 1)
            }))
        }) {
            return Err(invalid(&object.id, "作者材质图需要实际缺失的UV1"));
        }
        if let Some(key) = requested {
            if let Some(hash) = self.material_hashes.get(key) {
                return Ok(*hash);
            }
        }
        let graph_source = graph
            .as_ref()
            .map(|g| self.digest(g.author_graph().as_ref()))
            .transpose()?;
        let authored = self.digest(&(
            requested,
            revision,
            surface,
            textures,
            graph.as_ref().map(|g| g.digest()),
            graph_source,
        ))?;
        let mut references = Vec::new();
        references
            .try_reserve_exact(textures.texture_name_slots().len())
            .map_err(|_| CanvasHlodError::AllocationFailed("材质纹理摘要"))?;
        for key in textures.texture_keys() {
            references.push(self.texture_digest(key)?);
        }
        let mut hash = CanonicalHash::new(&mut self.used, self.limit);
        hash.value(&(authored, references)).map_err(map_hash)?;
        let result = hash.finish();
        if let Some(key) = requested {
            self.material_hashes.insert(key, result);
        }
        Ok(result)
    }
}
fn validate(
    surface: &RenderMaterialSurface,
    textures: &RenderMaterialTextures,
    id: &str,
    uv1: bool,
) -> Result<(), CanvasHlodError> {
    surface
        .validate()
        .and_then(|_| surface.validate_clearcoat(textures))
        .and_then(|_| surface.validate_specular(textures))
        .and_then(|_| surface.validate_glass(textures))
        .and_then(|_| surface.validate_surface_layers(textures))
        .and_then(|_| textures.validate_coordinates())
        .map_err(|_| invalid(id, "有效表面参数或采样坐标无效"))?;
    if textures.used_uv1() && !uv1 {
        return Err(invalid(id, "有效材质需要实际缺失的UV1"));
    }
    if surface.alpha_mode == RenderAlphaMode::Blend {
        return Err(invalid(id, "首层代理不支持Blend源"));
    }
    let transmitted = surface.transmission.is_some_and(|v| v.factor > 0.0);
    let full_metal = surface.metallic == 1.0 && textures.metallic_roughness.is_none();
    if transmitted && !full_metal {
        return Err(invalid(id, "首层代理不支持实际光学透射源"));
    }
    Ok(())
}
