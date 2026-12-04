//! Loop 细分的 Xor 稳定类型、错误和调用预算。

use std::fmt;

use super::IndexedTriangleMesh3;

/// Loop 细分迭代次数。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopSubdivisionOptions {
    /// 每轮将每个输入三角面拆分为四个三角面。
    pub iterations: usize,
}

/// 输入/输出规模及细分轮数限制。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopSubdivisionLimits {
    /// 输入顶点上限。
    pub max_input_vertices: usize,
    /// 输入三角形上限。
    pub max_input_triangles: usize,
    /// 输出顶点上限。
    pub max_output_vertices: usize,
    /// 输出三角形上限。
    pub max_output_triangles: usize,
    /// 细分迭代上限。
    pub max_iterations: usize,
}

impl Default for LoopSubdivisionLimits {
    fn default() -> Self {
        let limits = rcmg_mesh::LoopSubdivisionLimits::default();
        Self {
            max_input_vertices: limits.max_input_vertices,
            max_input_triangles: limits.max_input_triangles,
            max_output_vertices: limits.max_output_vertices,
            max_output_triangles: limits.max_output_triangles,
            max_iterations: limits.max_iterations,
        }
    }
}

/// 细分输入、拓扑或工作预算错误。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopSubdivisionError {
    /// RCMG 内核返回的验证或预算错误。
    Kernel(rcmg_mesh::LoopSubdivisionError),
}

impl fmt::Display for LoopSubdivisionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Kernel(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for LoopSubdivisionError {}

/// 可审计的输入/输出网格计数。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopSubdivisionReport {
    /// 输入顶点数量。
    pub input_vertices: usize,
    /// 输入三角形数量。
    pub input_triangles: usize,
    /// 输出顶点数量。
    pub output_vertices: usize,
    /// 输出三角形数量。
    pub output_triangles: usize,
    /// 执行的迭代次数。
    pub iterations: usize,
}

/// Loop 细分后的网格和计数摘要。
#[derive(Debug, Clone, PartialEq)]
pub struct LoopSubdivisionResult {
    /// 细分后可继续用于几何算法的索引三角网格。
    pub mesh: IndexedTriangleMesh3,
    /// 本次细分输入/输出规模。
    pub report: LoopSubdivisionReport,
}

/// 对有限、定向的流形三角网格执行带资源预算的 Loop 细分。
pub fn subdivide_loop_triangles(
    mesh: &IndexedTriangleMesh3,
    options: LoopSubdivisionOptions,
    limits: LoopSubdivisionLimits,
) -> Result<LoopSubdivisionResult, LoopSubdivisionError> {
    let result = rcmg_mesh::subdivide_loop_triangles(
        &rcmg_mesh::IndexedTriangleMesh {
            vertices: mesh.vertices.clone(),
            triangles: mesh.triangles.clone(),
        },
        rcmg_mesh::LoopSubdivisionOptions {
            iterations: options.iterations,
        },
        rcmg_mesh::LoopSubdivisionLimits {
            max_input_vertices: limits.max_input_vertices,
            max_input_triangles: limits.max_input_triangles,
            max_output_vertices: limits.max_output_vertices,
            max_output_triangles: limits.max_output_triangles,
            max_iterations: limits.max_iterations,
        },
    )
    .map_err(LoopSubdivisionError::Kernel)?;

    Ok(LoopSubdivisionResult {
        mesh: IndexedTriangleMesh3 {
            vertices: result.mesh.vertices,
            triangles: result.mesh.triangles,
        },
        report: LoopSubdivisionReport {
            input_vertices: result.report.input_vertices,
            input_triangles: result.report.input_triangles,
            output_vertices: result.report.output_vertices,
            output_triangles: result.report.output_triangles,
            iterations: result.report.iterations,
        },
    })
}

#[cfg(test)]
#[path = "subdivision/tests.rs"]
mod tests;
