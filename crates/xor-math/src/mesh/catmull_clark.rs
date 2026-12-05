//! 多边形细分的Xor门面；几何与拓扑权重仅由RCMG实现。
use std::fmt;

/// 仅含位置和有向多边形面的稳定输入；不隐式丢弃输入属性。
#[derive(Debug, Clone, PartialEq)]
pub struct IndexedPolygonMesh3 {
    /// 三维位置。
    pub vertices: Vec<[f32; 3]>,
    /// 多边形面环。
    pub faces: Vec<Vec<usize>>,
}

/// 位置/拓扑细分选项；目前仅提供经典边界平滑规则。
#[derive(Debug, Clone, Copy)]
pub struct CatmullClarkOptions {
    /// 正数轮数。
    pub iterations: usize,
}

/// 调用方预算；面角数独立限制以覆盖高边数多边形。
#[derive(Debug, Clone, Copy)]
pub struct CatmullClarkLimits {
    /// 输入顶点上限。
    pub max_input_vertices: usize,
    /// 输入面上限。
    pub max_input_faces: usize,
    /// 输入面角总数上限。
    pub max_input_corners: usize,
    /// 输出顶点上限。
    pub max_output_vertices: usize,
    /// 输出面上限。
    pub max_output_faces: usize,
    /// 输出面角总数上限。
    pub max_output_corners: usize,
    /// 最大迭代轮数。
    pub max_iterations: usize,
}
impl Default for CatmullClarkLimits {
    fn default() -> Self {
        let l = rcmg_mesh::CatmullClarkLimits::default();
        Self {
            max_input_vertices: l.max_input_vertices,
            max_input_faces: l.max_input_faces,
            max_input_corners: l.max_input_corners,
            max_output_vertices: l.max_output_vertices,
            max_output_faces: l.max_output_faces,
            max_output_corners: l.max_output_corners,
            max_iterations: l.max_iterations,
        }
    }
}

/// 内核的明确校验/预算失败。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CatmullClarkError(pub rcmg_mesh::CatmullClarkError);
impl fmt::Display for CatmullClarkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
impl std::error::Error for CatmullClarkError {}

/// 可序列化适配前的规模摘要。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CatmullClarkReport {
    /// 输入顶点。
    pub input_vertices: usize,
    /// 输入面。
    pub input_faces: usize,
    /// 输出顶点。
    pub output_vertices: usize,
    /// 输出面。
    pub output_faces: usize,
    /// 完成轮数。
    pub iterations: usize,
}

/// 完整结果，不包含UV/材质/锐边属性插值。
#[derive(Debug, Clone, PartialEq)]
pub struct CatmullClarkResult {
    /// 细分网格。
    pub mesh: IndexedPolygonMesh3,
    /// 规模摘要。
    pub report: CatmullClarkReport,
}

/// 共用RCMG的流形验证、经典权重和逐级分配预算。
pub fn subdivide_catmull_clark(
    mesh: &IndexedPolygonMesh3,
    options: CatmullClarkOptions,
    l: CatmullClarkLimits,
) -> Result<CatmullClarkResult, CatmullClarkError> {
    let result = rcmg_mesh::subdivide_catmull_clark(
        &kernel_mesh(mesh),
        rcmg_mesh::CatmullClarkOptions {
            iterations: options.iterations,
        },
        kernel_limits(l),
    )
    .map_err(CatmullClarkError)?;
    Ok(from_kernel(result))
}

pub(super) fn kernel_mesh(mesh: &IndexedPolygonMesh3) -> rcmg_mesh::IndexedPolygonMesh {
    rcmg_mesh::IndexedPolygonMesh {
        vertices: mesh.vertices.clone(),
        faces: mesh.faces.clone(),
    }
}

pub(super) fn kernel_limits(l: CatmullClarkLimits) -> rcmg_mesh::CatmullClarkLimits {
    rcmg_mesh::CatmullClarkLimits {
        max_input_vertices: l.max_input_vertices,
        max_input_faces: l.max_input_faces,
        max_input_corners: l.max_input_corners,
        max_output_vertices: l.max_output_vertices,
        max_output_faces: l.max_output_faces,
        max_output_corners: l.max_output_corners,
        max_iterations: l.max_iterations,
    }
}

pub(super) fn from_kernel(result: rcmg_mesh::CatmullClarkResult) -> CatmullClarkResult {
    let r = result.report;
    CatmullClarkResult {
        mesh: IndexedPolygonMesh3 {
            vertices: result.mesh.vertices,
            faces: result.mesh.faces,
        },
        report: CatmullClarkReport {
            input_vertices: r.input_vertices,
            input_faces: r.input_faces,
            output_vertices: r.output_vertices,
            output_faces: r.output_faces,
            iterations: r.iterations,
        },
    }
}
