//! 属性细分的 Xor 门面；共享 RCMG 纯数据合同，禁止平行维护 UV 或材质模型。

use super::catmull_clark::{from_kernel, kernel_limits, kernel_mesh};
use super::{CatmullClarkLimits, CatmullClarkOptions, CatmullClarkResult, IndexedPolygonMesh3};

pub use rcmg_mesh::{
    CatmullClarkAttributeBudget, CatmullClarkAttributeError, CatmullClarkAttributeLimits,
    CatmullClarkAttributes,
};

/// 原位置/拓扑结果与按同一面角顺序生成的属性。
#[derive(Debug, Clone, PartialEq)]
pub struct CatmullClarkAttributedResult {
    /// 原数学门面的位置/拓扑输出。
    pub subdivision: CatmullClarkResult,
    /// 面标签与保留接缝的 LINEAR_ALL UV。
    pub attributes: CatmullClarkAttributes,
}

/// 原位置核一次求值，追加有独立预算的面材质和线性面角 UV。
pub fn subdivide_catmull_clark_with_attributes(
    mesh: &IndexedPolygonMesh3,
    attributes: &CatmullClarkAttributes,
    options: CatmullClarkOptions,
    limits: CatmullClarkLimits,
    attribute_limits: CatmullClarkAttributeLimits,
) -> Result<CatmullClarkAttributedResult, CatmullClarkAttributeError> {
    let result = rcmg_mesh::subdivide_catmull_clark_with_attributes(
        &kernel_mesh(mesh),
        attributes,
        rcmg_mesh::CatmullClarkOptions {
            iterations: options.iterations,
        },
        kernel_limits(limits),
        attribute_limits,
    )?;
    Ok(CatmullClarkAttributedResult {
        subdivision: from_kernel(result.subdivision),
        attributes: result.attributes,
    })
}
