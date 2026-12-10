//! 作者输入的只读收据；不从页面预设猜测实际资产。
use super::*;
impl StudioInputs {
    #[cfg(target_arch = "wasm32")]
    pub fn material_report(&self) -> serde_json::Value {
        if let Selection::Board(board) = self.selection {
            serde_json::json!({"board":format!("{board:?}"),"enabled":!self.comparison_disabled,
                "sphere_radius_m":if board==material_board::Board::Matrix {0.5}else{0.72},
                "center_m":[0.,board.center_y(),0.],"materials":self.assets.materials.iter().map(|m|serde_json::json!({"key":m.key,"label":m.label,"surface":m.surface,"textures":m.textures})).collect::<Vec<_>>(),
                "normal_source":(board==material_board::Board::Normal).then_some("Khronos ToyCar / 原法线槽、原mip与采样合同"),
                "shared_meshes":self.assets.meshes.len()})
        } else if let Selection::Instances(side) = self.selection {
            serde_json::json!({"instances":side * side,"unique_meshes":self.assets.meshes.len(),
                "materials":self.assets.materials.len(),"cube_edge_m":1.,"spacing_m":1.5,
                "width_m":(side-1) as f32 * 1.5 + 1.,"scope":"作者目录计数；GPU结果见生产诊断，不代表HISM效率验收"})
        } else {
            serde_json::Value::Null
        }
    }
}
