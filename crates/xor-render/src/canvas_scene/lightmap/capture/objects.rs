//! 静态对象与其实际全LOD来源共同进入receipt；缺层保留缺失身份。
use super::context::{allocation, error, SourceContext};
use crate::canvas_scene::{lightmap::CanvasLightmapError, CanvasSceneObject};
impl<'a> SourceContext<'a> {
    pub(super) fn object_digest<C: Copy + Into<f64>>(
        &mut self,
        object: &CanvasSceneObject<C>,
    ) -> Result<[u8; 32], CanvasLightmapError> {
        let position = object.position.map(Into::into);
        if position.iter().any(|v: &f64| !v.is_finite())
            || object
                .rotation_degrees
                .iter()
                .chain(&object.scale)
                .any(|v| !v.is_finite())
            || object.scale.contains(&0.0)
        {
            return Err(error("lightmap静态作者TRS无效"));
        }
        let transform = self.digest(&(
            &object.id,
            position.map(f64::to_bits),
            object.rotation_degrees,
            object.scale,
            object.visible,
            object.renderable,
            object.layers,
            object.lighting_layers,
            object.cast_shadows,
            object.shadow_caster_policy,
        ))?;
        let mut slots = Vec::new();
        let geometry = if let Some(key) = object.mesh_asset.as_deref() {
            let mesh = *self
                .meshes
                .get(key)
                .ok_or_else(|| error("lightmap模型缺失"))?;
            let geometry = self.mesh_digest(key)?;
            slots
                .try_reserve_exact(mesh.submeshes.len())
                .map_err(allocation)?;
            for slot in &mesh.submeshes {
                slots.push(self.material_digest(
                    object,
                    slot.material_slot as usize,
                    slot.default_material.as_deref(),
                    slot.uv1_available,
                )?);
            }
            let mut lod_geometry = Vec::new();
            if let Some(chain) = self.lods.get(key).copied() {
                lod_geometry
                    .try_reserve_exact(chain.levels.len())
                    .map_err(allocation)?;
                for level in &chain.levels {
                    let level_digest = if let Some(level_mesh) =
                        self.meshes.get(level.mesh_key.as_str()).copied()
                    {
                        for slot in &level_mesh.submeshes {
                            slots.push(self.material_digest(
                                object,
                                slot.material_slot as usize,
                                slot.default_material.as_deref(),
                                slot.uv1_available,
                            )?);
                        }
                        Some(self.mesh_digest(&level.mesh_key)?)
                    } else {
                        None
                    };
                    lod_geometry.push((level, level_digest));
                }
                self.digest(&(geometry, chain.base_revision, chain.revision, lod_geometry))?
            } else {
                geometry
            }
        } else {
            slots.push(self.material_digest(object, 0, None, false)?);
            self.digest(&("xor-builtin-static-geometry/1", object.shape))?
        };
        self.digest(&(transform, geometry, slots))
    }
}
