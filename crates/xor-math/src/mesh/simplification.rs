//! 拓扑保护 QEM 三角网格简化的稳定 Xor 门面。

use std::fmt;

/// 顶点和三角形索引组成的三维网格；坐标单位由调用方定义。
#[derive(Debug, Clone, PartialEq)]
pub struct IndexedTriangleMesh3 {
    /// 三维位置，必须是有限 f32。
    pub vertices: Vec<[f32; 3]>,
    /// 三角形顶点索引，必须落在 `vertices` 范围内。
    pub triangles: Vec<[usize; 3]>,
}

/// 单次简化参数；误差和焊接容差使用与输入网格相同的长度单位。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshSimplificationOptions {
    /// 希望达到的最大三角形数量。
    pub target_triangle_count: usize,
    /// 最大允许的 QEM 折叠误差估计，必须是有限非负数。
    pub maximum_error: f64,
    /// 输入位置焊接距离，必须是有限正数。
    pub weld_tolerance: f64,
    /// 是否禁止折叠开放边界。
    pub preserve_boundaries: bool,
    /// 保护大于该角度的锐边，单位为度，范围为 `[0, 180)`。
    pub feature_angle_degrees: f64,
    /// 本次调用允许的最大边折叠数。
    pub maximum_collapses: usize,
}

/// 调用方为输入及算法工作设置的上限。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeshSimplificationLimits {
    /// 输入顶点上限。
    pub max_vertices: usize,
    /// 输入三角形上限。
    pub max_triangles: usize,
    /// 允许的边折叠上限。
    pub max_collapses: usize,
}

impl Default for MeshSimplificationLimits {
    fn default() -> Self {
        Self {
            max_vertices: 256,
            max_triangles: 512,
            max_collapses: 64,
        }
    }
}

/// 简化结果的可审计统计；误差是 QEM 折叠估计，不是 Hausdorff 距离证明。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshSimplificationReport {
    /// 输入坐标位模式与三角形顺序的确定性指纹。
    pub source_fingerprint: u64,
    /// 输入三角形数。
    pub original_triangle_count: usize,
    /// 输出三角形数。
    pub result_triangle_count: usize,
    /// 接受的边折叠数。
    pub collapse_count: usize,
    /// 已接受折叠中的最大 QEM 误差估计。
    pub maximum_accepted_error_estimate: f64,
    /// 输出是否达到目标三角形数量。
    pub target_reached: bool,
}

/// 简化后的网格和报告。
#[derive(Debug, Clone, PartialEq)]
pub struct MeshSimplificationResult {
    /// 生成的索引三角网格。
    pub mesh: IndexedTriangleMesh3,
    /// 本次简化统计。
    pub report: MeshSimplificationReport,
}

/// 网格、参数或调用预算不符合合同。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeshSimplificationError {
    /// 输入网格不含顶点/三角形，索引越界或包含非有限坐标。
    InvalidMesh,
    /// 目标、误差、容差、特征角或折叠数无效。
    InvalidOptions,
    /// 输入顶点数超过调用方限制。
    VertexBudget { requested: usize, maximum: usize },
    /// 输入三角形数超过调用方限制。
    TriangleBudget { requested: usize, maximum: usize },
    /// 参数申请的折叠数超过调用方限制。
    CollapseBudget { requested: usize, maximum: usize },
}

impl fmt::Display for MeshSimplificationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMesh => formatter.write_str("索引三角网格无效"),
            Self::InvalidOptions => formatter.write_str("网格简化参数无效"),
            Self::VertexBudget { requested, maximum } => {
                write!(formatter, "顶点数{requested}超过预算{maximum}")
            }
            Self::TriangleBudget { requested, maximum } => {
                write!(formatter, "三角形数{requested}超过预算{maximum}")
            }
            Self::CollapseBudget { requested, maximum } => {
                write!(formatter, "折叠数{requested}超过预算{maximum}")
            }
        }
    }
}

impl std::error::Error for MeshSimplificationError {}

/// 调用 RCMG 确定性 QEM 简化，并先检查输入规模及折叠工作预算。
pub fn simplify_indexed_triangle_mesh(
    mesh: &IndexedTriangleMesh3,
    options: MeshSimplificationOptions,
    limits: MeshSimplificationLimits,
) -> Result<MeshSimplificationResult, MeshSimplificationError> {
    if mesh.vertices.len() > limits.max_vertices {
        return Err(MeshSimplificationError::VertexBudget {
            requested: mesh.vertices.len(),
            maximum: limits.max_vertices,
        });
    }
    if mesh.triangles.len() > limits.max_triangles {
        return Err(MeshSimplificationError::TriangleBudget {
            requested: mesh.triangles.len(),
            maximum: limits.max_triangles,
        });
    }
    if options.maximum_collapses > limits.max_collapses {
        return Err(MeshSimplificationError::CollapseBudget {
            requested: options.maximum_collapses,
            maximum: limits.max_collapses,
        });
    }
    if options.target_triangle_count == 0
        || options.target_triangle_count > mesh.triangles.len()
        || !options.maximum_error.is_finite()
        || options.maximum_error < 0.0
        || !options.weld_tolerance.is_finite()
        || options.weld_tolerance <= 0.0
        || !options.feature_angle_degrees.is_finite()
        || !(0.0..180.0).contains(&options.feature_angle_degrees)
        || options.maximum_collapses == 0
    {
        return Err(MeshSimplificationError::InvalidOptions);
    }
    let result = rcmg_mesh::simplify_indexed_triangle_mesh(
        &rcmg_mesh::IndexedTriangleMesh {
            vertices: mesh.vertices.clone(),
            triangles: mesh.triangles.clone(),
        },
        rcmg_mesh::MeshSimplificationOptions {
            target_triangle_count: options.target_triangle_count,
            maximum_error: options.maximum_error,
            weld_tolerance: options.weld_tolerance,
            preserve_boundaries: options.preserve_boundaries,
            feature_angle_degrees: options.feature_angle_degrees,
            maximum_collapses: options.maximum_collapses,
        },
    )
    .map_err(|error| match error {
        rcmg_mesh::MeshSimplificationError::InvalidMesh => MeshSimplificationError::InvalidMesh,
        rcmg_mesh::MeshSimplificationError::InvalidOptions => {
            MeshSimplificationError::InvalidOptions
        }
    })?;
    Ok(MeshSimplificationResult {
        mesh: IndexedTriangleMesh3 {
            vertices: result.mesh.vertices,
            triangles: result.mesh.triangles,
        },
        report: MeshSimplificationReport {
            source_fingerprint: result.report.source_fingerprint,
            original_triangle_count: result.report.original_triangle_count,
            result_triangle_count: result.report.result_triangle_count,
            collapse_count: result.report.collapse_count,
            maximum_accepted_error_estimate: result.report.maximum_accepted_error,
            target_reached: result.report.target_reached,
        },
    })
}

#[cfg(test)]
#[path = "simplification/tests.rs"]
mod tests;
