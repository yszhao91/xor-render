//! indexed动画姿态的借用增量；原Runtime唯一求值器仍持有姿态权威。
use std::sync::Arc;
use xor_asset::ModelDynamicScene;

/// 同source/revision的完整单对象候选；Renderer联合验证后才更新原未来事务。
/// skin矩阵已包含同源IBM与唯一import_scale，GPU不能再次相乘。
#[derive(Debug)]
pub struct CanvasAnimationPoseUpdate<'a> {
    pub object_id: &'a str,
    pub mesh_key: &'a str,
    pub mesh_revision: u64,
    pub pose_revision: u64,
    pub source: &'a Arc<ModelDynamicScene>,
    pub global_transforms: &'a [[[f64; 4]; 4]],
    /// 与完整node目录配对的有限原序权重，None属性已冷展开为零差值。
    pub morph_weights: &'a [Vec<f32>],
    pub skin_matrices: &'a [Vec<[[f64; 4]; 4]>],
}
