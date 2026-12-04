//! 内建几何的确定拓扑合同；不对任意导入网格猜测模型边。

use std::ops::Range;

use crate::canvas_scene::CanvasSceneShape;

/// 对应MeshBuilder::cube前、后四角的十二条模型边；锐边重复顶点只选同位置代表。
const CUBE_EDGES: [u32; 24] = [
    0, 1, 1, 2, 2, 3, 3, 0, 4, 5, 5, 6, 6, 7, 7, 4, 0, 5, 1, 4, 2, 7, 3, 6,
];

/// 对应MeshBuilder::plane顺序四角；三角化内部对角线不属于平面边界。
const PLANE_EDGES: [u32; 8] = [0, 1, 1, 2, 2, 3, 3, 0];

pub(in crate::canvas_wgpu::scene::mesh) fn append_builtin_edges(
    indices: &mut Vec<u32>,
    shape: CanvasSceneShape,
    vertex_base: u32,
    triangles: Range<u32>,
) -> Range<u32> {
    let Some(edges) = canonical_edges(shape) else {
        return super::append_unique_edges(indices, triangles);
    };
    super::append_explicit_edges(indices, vertex_base, edges)
}

pub(in crate::canvas_wgpu::scene::mesh) fn builtin_edge_index_count(
    shape: CanvasSceneShape,
) -> Option<usize> {
    canonical_edges(shape).map(<[u32]>::len)
}

fn canonical_edges(shape: CanvasSceneShape) -> Option<&'static [u32]> {
    match shape {
        CanvasSceneShape::Cube => Some(&CUBE_EDGES),
        CanvasSceneShape::Plane => Some(&PLANE_EDGES),
        // 球体当前内建路径保留兼容线框；CAD解析球体由领域显式曲线资产接续。
        CanvasSceneShape::Sphere => None,
    }
}
