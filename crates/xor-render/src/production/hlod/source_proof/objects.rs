//! 绝对作者位置与有效绘制源；交互选择不是来源内容，运行期会强制fine。
use super::{context::SourceContext, invalid, map_hash, CanonicalHash};
use crate::canvas_scene::CanvasHlodError;

impl<'a, C: Copy + Into<f64>> SourceContext<'a, C> {
    pub(super) fn object_digest(&mut self, id: &str) -> Result<[u8; 32], CanvasHlodError> {
        let object = *self
            .objects
            .get(id)
            .ok_or_else(|| invalid(id, "来源对象不存在"))?;
        if object.wind.is_some_and(|wind| wind.enabled) {
            return Err(invalid(id, "静态代理不支持启用风动来源"));
        }
        let position = object.position.map(Into::into);
        if position.iter().any(|v| !v.is_finite())
            || object
                .rotation_degrees
                .iter()
                .chain(&object.scale)
                .any(|v| !v.is_finite())
        {
            return Err(invalid(id, "来源变换必须有限"));
        }
        let mut references = Vec::new();
        if let Some(key) = object.mesh_asset.as_deref() {
            self.append_mesh_materials(object, key, &mut references)?;
            if let Some(cache) = self.cache {
                if let Some(chain) = cache.lods.get(key) {
                    references.push(chain.digest);
                    for level in &chain.levels {
                        self.append_mesh_materials(object, level, &mut references)?;
                    }
                }
            } else if let Some(chain) = self
                .assets
                .mesh_lods
                .iter()
                .find(|c| c.base_mesh_key == key)
            {
                references.push(self.digest(chain)?);
                for level in &chain.levels {
                    self.append_mesh_materials(object, &level.mesh_key, &mut references)?;
                }
            }
        } else {
            references
                .try_reserve_exact(1)
                .map_err(|_| CanvasHlodError::AllocationFailed("内置材质摘要"))?;
            references.push(self.material_digest(object, 0, None, false)?);
        }
        let mut hash = CanonicalHash::new(&mut self.used, self.limit);
        hash.value(&(
            object.id.as_str(),
            position,
            object.rotation_degrees,
            object.scale,
            object.layers,
            object.lighting_layers,
            object.shape,
            object.visible,
            object.renderable,
            object.cast_shadows,
            object.shadow_caster_policy,
            object.mesh_asset.as_deref(),
            references,
        ))
        .map_err(map_hash)?;
        Ok(hash.finish())
    }
    fn append_mesh_materials(
        &mut self,
        object: &'a crate::canvas_scene::CanvasSceneObject<C>,
        key: &'a str,
        output: &mut Vec<[u8; 32]>,
    ) -> Result<(), CanvasHlodError> {
        if let Some(cache) = self.cache {
            let mesh = cache
                .meshes
                .get(key)
                .ok_or_else(|| invalid(key, "绘制来源冷摘要缺失"))?;
            output
                .try_reserve(mesh.slots.len() + 1)
                .map_err(|_| CanvasHlodError::AllocationFailed("缓存绘制闭包"))?;
            output.push(
                mesh.digest
                    .ok_or_else(|| invalid(key, "首层代理不支持动态来源"))?,
            );
            for slot in &mesh.slots {
                super::cache::validate_cached_slot(object, slot, self.materials)?;
                output.push(self.material_digest(
                    object,
                    slot.material_slot,
                    slot.default_material.as_deref(),
                    slot.uv1,
                )?);
            }
            return Ok(());
        }
        let mesh = *self
            .meshes
            .get(key)
            .ok_or_else(|| invalid(key, "绘制网格不存在"))?;
        output
            .try_reserve(mesh.submeshes.len() + 1)
            .map_err(|_| CanvasHlodError::AllocationFailed("绘制闭包摘要"))?;
        output.push(self.mesh_digest(key)?);
        for slot in &mesh.submeshes {
            let selected = object.material.selected_key(
                slot.material_slot as usize,
                slot.default_material.as_deref(),
            );
            let material = selected.and_then(|k| self.materials.get(k));
            let surface = material.map_or(&object.material.inline_surface, |m| &m.surface);
            let textures = material.map_or(&object.material.inline_textures, |m| &m.textures);
            surface
                .validate_anisotropy_geometry(textures, mesh, slot)
                .map_err(|_| invalid(&object.id, "各向异性源缺少实际有效切线框架"))?;
            output.push(self.material_digest(
                object,
                slot.material_slot as usize,
                slot.default_material.as_deref(),
                slot.uv1_available,
            )?);
        }
        Ok(())
    }
}
