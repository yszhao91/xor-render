//! 冷路径结构校验先于解析；缺失引用不能掩盖非法元数据。
use std::collections::HashSet;

use super::{RenderMeshLodChain, RenderMeshLodValidationError as Error};
use crate::production::RenderMeshAsset;

impl RenderMeshLodChain {
    pub fn validate(&self) -> Result<(), Error> {
        if self.base_mesh_key.trim().is_empty() {
            return Err(Error::EmptyKey);
        }
        u32::try_from(self.levels.len()).map_err(|_| Error::CapacityExceeded)?;
        let mut keys = HashSet::new();
        keys.insert(self.base_mesh_key.as_str());
        let mut error = 0.0;
        for level in &self.levels {
            if level.mesh_key.trim().is_empty() {
                return Err(Error::EmptyKey);
            }
            if !keys.insert(level.mesh_key.as_str()) {
                return Err(Error::DuplicateLevel);
            }
            if !level.geometric_error_local.is_finite() || level.geometric_error_local < 0.0 {
                return Err(Error::InvalidMetric);
            }
            // 共面精确重三角化可有零误差；局部误差非降，实际距离由投影度量决定。
            if level.geometric_error_local < error {
                return Err(Error::UnorderedMetric);
            }
            error = level.geometric_error_local;
        }
        Ok(())
    }
}

pub(super) fn material_layout(base: &RenderMeshAsset, mesh: &RenderMeshAsset) -> Result<(), Error> {
    if base.submeshes.len() != mesh.submeshes.len()
        || base
            .submeshes
            .iter()
            .zip(&mesh.submeshes)
            .any(|(left, right)| {
                left.primitive != right.primitive || left.material_slot != right.material_slot
                    || left.default_material != right.default_material
                    // 当前LOD共用材质绑定，不能把不同作者切线来源偷偷统一为导数。
                    || left.tangent_tex_coord != right.tangent_tex_coord
            })
    {
        return Err(Error::MaterialLayoutMismatch);
    }
    Ok(())
}
