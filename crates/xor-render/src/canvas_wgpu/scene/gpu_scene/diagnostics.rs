//! 诊断只借已提交唯一持久参数表；冷mesh数组成功释放后仍沿实际draw引用解析。
use super::{abi::ObjectRef, GpuSceneTables, MaterialParameters};
impl GpuSceneTables {
    pub(in crate::canvas_wgpu::scene) fn probe_material_row(
        &self,
        draw: u32,
    ) -> Option<(u32, MaterialParameters)> {
        material_row(&self.references.values, &self.materials.values, draw)
    }
}
fn material_row(
    references: &[ObjectRef],
    parameters: &[MaterialParameters],
    draw: u32,
) -> Option<(u32, MaterialParameters)> {
    let slot = references.get(draw as usize)?.material_slot;
    Some((slot, *parameters.get(slot as usize)?))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn terrain_material_probe_uses_committed_remapped_rows_not_cold_draw_indices() {
        let references = [
            ObjectRef {
                material_slot: 2,
                ..Default::default()
            },
            ObjectRef {
                material_slot: 0,
                ..Default::default()
            },
        ];
        let mut parameters = [MaterialParameters::default(); 3];
        // 使用合法HDR值区分行；ABI10作者presence不再承载目录序号。
        parameters[0].emissive[0] = 7.;
        parameters[2].emissive[0] = 3.;
        assert_eq!(material_row(&references, &parameters, 0).unwrap().0, 2);
        assert_eq!(
            material_row(&references, &parameters, 0)
                .unwrap()
                .1
                .emissive[0],
            3.
        );
        assert_eq!(
            material_row(&references, &parameters, 1)
                .unwrap()
                .1
                .emissive[0],
            7.
        );
        parameters[2].emissive[0] = 5.;
        assert_eq!(
            material_row(&references, &parameters, 0)
                .unwrap()
                .1
                .emissive[0],
            5.
        );
        assert!(material_row(&references, &parameters[..2], 0).is_none());
        assert!(material_row(&references, &parameters, 2).is_none());
    }
}
