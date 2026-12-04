//! 动态域判断按真实已接收mesh/LOD目录一次缓存，不逐实例全目录扫描。
use super::context::{error, SourceContext};
use crate::canvas_scene::lightmap::CanvasLightmapError;
impl<'a> SourceContext<'a> {
    pub(super) fn is_dynamic_mesh(&mut self, key: &str) -> Result<bool, CanvasLightmapError> {
        if let Some(value) = self.dynamic_meshes.get(key) {
            return Ok(*value);
        }
        let base = *self
            .meshes
            .get(key)
            .ok_or_else(|| error("实际模型来源缺失"))?;
        let mut dynamic = base.animation.is_some();
        if let Some(chain) = self.lods.get(key) {
            dynamic |= chain.levels.iter().any(|level| {
                self.meshes
                    .get(level.mesh_key.as_str())
                    .is_some_and(|mesh| mesh.animation.is_some())
            });
        }
        self.dynamic_meshes.insert(base.key.as_str(), dynamic);
        Ok(dynamic)
    }
}
