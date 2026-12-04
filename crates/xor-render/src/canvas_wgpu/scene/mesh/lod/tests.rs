//! 真实作者三角/边的纯容量与共享地址合同；不执行 GPU 或镜像选层 Shader。
use super::geometry::*;
use crate::production::{
    RenderMeshAsset, RenderMeshLodValidationError as Error, RenderMeshVertex, RenderSubmesh,
};

fn mesh(key: &str, triangles: Vec<u32>) -> RenderMeshAsset {
    let count = triangles.len() as u32;
    RenderMeshAsset {
        animation: None,
        uv1: None,
        key: key.into(),
        revision: 1,
        vertices: [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
        ]
        .map(|position| RenderMeshVertex {
            position,
            normal: [0.0, 0.0, 1.0],
            uv: [0.0; 2],
            tangent: [1.0, 0.0, 0.0, 1.0],
        })
        .into(),
        indices: triangles.into(),
        submeshes: vec![RenderSubmesh {
            primitive: Default::default(),
            volume_transform: None,
            uv1_available: false,

            tangent_tex_coord: 0,
            edge_indices: None,
            index_start: 0,
            index_count: count,
            material_slot: 7,
            default_material: None,
        }],
    }
}

#[test]
fn unique_edges_and_rebased_triangle_ranges_share_one_physical_geometry() {
    let base = mesh("base", vec![0, 1, 2, 2, 1, 3]);
    let same = base.clone();
    // 前缀3顶点+实际4顶点=7×72=504B；22个IB元素=88B。
    let plan = LodGeometryPlan::new([&base, &same], [3, 6], 504).unwrap();
    assert_eq!(plan.geometries.len(), 1);
    assert_eq!((plan.vertex_count, plan.index_count), (7, 22));
    assert_eq!(
        (plan.required_vertex_bytes, plan.required_index_bytes),
        (504, 88)
    );
    let geometry = &plan.geometries[0];
    assert_eq!(geometry.vertices, 3..7);
    assert_eq!(geometry.submeshes[0].triangles, 6..12);
    assert_eq!(geometry.submeshes[0].edges, 12..22);
    assert_eq!(geometry.submeshes[0].material_slot, 7);
    assert_eq!(&geometry.indices[..6], &[3, 4, 5, 5, 4, 6]);
    assert_eq!(&geometry.indices[6..], &[3, 4, 3, 5, 4, 5, 4, 6, 5, 6]);
}

#[test]
fn independent_levels_have_distinct_geometry_but_no_instance_identity_rows() {
    let base = mesh("base", vec![0, 1, 2, 2, 1, 3]);
    let low = mesh("low", vec![0, 1, 2]);
    // 两独立层各4顶点=8×72=576B；别名不重复计，IB为25×4=100B。
    let plan = LodGeometryPlan::new([&base, &low, &base, &low], [0, 0], 576).unwrap();
    assert_eq!(plan.geometries.len(), 2);
    assert_eq!((plan.vertex_count, plan.index_count), (8, 25));
    assert_eq!(plan.geometries[1].vertices, 4..8);
    assert_eq!(plan.geometries[1].submeshes[0].triangles, 16..19);
    assert_eq!(plan.geometries[1].submeshes[0].edges, 19..25);
    // 计划仅返回几何，源 DrawRef/ObjectMetadata 的生成不属于本模块。
    assert_eq!(&plan.geometries[1].indices[..3], &[4, 5, 6]);
}

#[test]
fn explicit_feature_edges_are_rebased_and_empty_edges_suppress_triangle_wireframe() {
    let mut base = mesh("cad", vec![0, 1, 2, 2, 1, 3]);
    base.submeshes[0].edge_indices = Some([0, 3].into());
    let plan = LodGeometryPlan::new([&base], [3, 6], 504).unwrap();
    assert_eq!(plan.geometries[0].submeshes[0].edges, 12..14);
    assert_eq!(&plan.geometries[0].indices[6..], &[3, 6]);
    assert_eq!(plan.required_index_bytes, 14 * 4);
    base.submeshes[0].edge_indices = Some([].into());
    let empty = LodGeometryPlan::new([&base], [0, 0], 288).unwrap();
    assert_eq!(empty.geometries[0].submeshes[0].edges, 6..6);
    assert_eq!(empty.geometries[0].indices, [0, 1, 2, 2, 1, 3]);
}

#[test]
fn exact_capacity_admits_and_one_byte_less_rejects_whole_plan() {
    let base = mesh("base", vec![0, 1, 2]);
    // 此源仍保存4个真实顶点：4×72=288B；三角+三条唯一边IB=9×4=36B。
    assert!(LodGeometryPlan::new([&base], [0, 0], 288).is_ok());
    assert!(matches!(
        LodGeometryPlan::new([&base], [0, 0], 287),
        Err(Error::CapacityExceeded)
    ));
    assert_eq!(base.indices.as_ref(), [0, 1, 2]);
}

#[test]
fn duplicate_logical_key_with_different_physical_storage_is_not_aliased() {
    let left = mesh("base", vec![0, 1, 2]);
    let right = mesh("base", vec![0, 1, 2]);
    assert!(matches!(
        LodGeometryPlan::new([&left, &right], [0, 0], 1024),
        Err(Error::DuplicateMeshKey)
    ));
}

#[test]
fn address_limit_and_large_prefix_reject_before_truncation() {
    let base = mesh("base", vec![0, 1, 2]);
    assert!(matches!(
        LodGeometryPlan::new([&base], [u64::from(u32::MAX) - 3, 0], u64::MAX),
        Err(Error::CapacityExceeded)
    ));
    assert!(matches!(
        LodGeometryPlan::new([&base], [0, u64::from(u32::MAX) - 2], u64::MAX),
        Err(Error::CapacityExceeded)
    ));
    assert!(matches!(
        LodGeometryPlan::new([&base], [u64::MAX, 0], u64::MAX),
        Err(Error::CapacityExceeded)
    ));
}

#[test]
fn multiple_slots_have_separate_edge_ranges_and_degenerate_edges_are_ignored() {
    let mut source = mesh("base", vec![0, 0, 1, 2, 1, 3]);
    source.submeshes[0].index_count = 3;
    source.submeshes.push(RenderSubmesh {
        primitive: Default::default(),
        volume_transform: None,
        uv1_available: false,

        tangent_tex_coord: 0,
        edge_indices: None,
        index_start: 3,
        index_count: 3,
        material_slot: 9,
        default_material: None,
    });
    // 多材质仍仅4个物理顶点=288B，14个实际IB元素=56B。
    let plan = LodGeometryPlan::new([&source], [0, 0], 288).unwrap();
    assert_eq!(plan.geometries[0].submeshes[0].edges, 6..8);
    assert_eq!(plan.geometries[0].submeshes[1].edges, 8..14);
    assert_eq!(plan.index_count, 14);
    assert_eq!(&plan.geometries[0].indices[6..8], &[0, 1]);
}
