//! 使用提交后的参数表判定整个物理段。任一批次混入局部灯、自发光、附加光学层或工具即回原入口。
use super::super::super::{materials::MaterialParameters, mesh::SceneBatch, SceneRenderer};

pub(super) fn builtin(batch: &SceneBatch) -> bool {
    batch.wind_recipe.is_some()
        && batch.material_key.program_digest().is_none()
        && !batch.material_key.glass()
        && batch.material_key.control_key().is_none()
}

/// 静态地形只允许已验证的原始 Grid、无蒙皮、无覆盖或透射。每段所有 LOD 都须满足。
pub(super) fn terrain(batch: &SceneBatch) -> bool {
    batch.terrain_patch_bounds.is_some()
        && batch.material_key.normal_key().is_some()
        && batch.wind_recipe.is_none()
        && !batch.primitive.is_authored_line()
        && batch.material.surface.alpha_mode == crate::production::RenderAlphaMode::Opaque
        && batch.material.surface.mask_coverage != xor_asset::MaterialMaskCoverage::AreaHash
        && !batch.material_key.glass()
        && batch.draw_domain == super::super::super::mesh::SceneDrawDomain::Scene
}

fn standard(row: &MaterialParameters) -> bool {
    row.optics[1] == 0.
        && row.optics[2] == 0.
        && row.optics[3] == 0.
        && row.flags[0] == 0.
        && row.transmission[3] == 0.
        && (row.emissive[3] == 0. || row.emissive[..3] == [0.; 3])
}

pub(super) fn eligible(scene: &SceneRenderer, mut batches: impl Iterator<Item = usize>) -> bool {
    if scene.lighting.local_count != 0 || !scene.local_lighting.table.rows.is_empty() {
        return false;
    }
    let mut last = None;
    batches.all(|i| {
        if last == Some(i) {
            return true;
        }
        last = Some(i);
        let batch = &scene.mesh.batches[i];
        batch.opaque_wind_depth()
            && batch.default_optics()
            && batch.draw_domain == super::super::super::mesh::SceneDrawDomain::Scene
            && batch.instances.clone().all(|draw| {
                scene
                    .instance_buffers
                    .material_parameters_for_draw(draw)
                    .as_ref()
                    .is_some_and(|row| {
                        standard(row) && row.flags[3] == -1.0 && row.coverage[0] != 1
                    })
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn emissive_and_nonstandard_rows_do_not_enter_compact_wind() {
        let mut row = MaterialParameters::default();
        assert!(standard(&row));
        row.emissive = [0., 1., 0., 0.5];
        assert!(!standard(&row));
        row.emissive[3] = 0.;
        assert!(standard(&row));
        for i in 1..=3 {
            row.optics[i] = 1.;
            assert!(!standard(&row));
            row.optics[i] = 0.;
        }
    }
}
