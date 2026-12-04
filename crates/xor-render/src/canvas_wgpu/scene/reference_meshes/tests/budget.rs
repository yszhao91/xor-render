//! 索引复用原CPU预算合同：同步按阶段，Worker逻辑/物理/索引联合。
use super::*;
use crate::canvas_wgpu::{
    scene::{
        cpu_preparation::mesh_capacity_bytes,
        mesh::{SceneMesh, SceneMeshAssetView},
    },
    CanvasRenderError,
};

#[test]
fn reference_bvh_preserves_stage_budget_and_charges_joint_retained_geometry() {
    let sources = sources(3);
    let scene = CanvasSceneSnapshot {
        objects: vec![object("tile")],
        ..Default::default()
    };
    // 模拟逻辑几何已占用超过单阶段上限；并非超过Device单页上限就不能分页。
    let mesh = SceneMesh {
        indices: Vec::with_capacity(4096),
        ..Default::default()
    };
    let retained = mesh_capacity_bytes(&mesh);
    assert!(retained > 4096);
    let prepare = |stage_limit, joint_limit| {
        ReferenceMeshes::prepare_for_mesh(
            &scene,
            &SceneMeshAssetView {
                meshes: &sources,
                terrains: &HashMap::new(),
                controls: &HashMap::new(),
                lods: &HashMap::new(),
                max_buffer_size: 216,
                geometry_page_bytes: 4096,
                geometry_prepare_limit_bytes: stage_limit,
                joint_cpu_limit: joint_limit,
                lod_enabled: false,
                cancel: None,
            },
            &mesh,
        )
    };
    let stage = prepare(4096, None).unwrap();
    assert!(stage.capacity_bytes() > 0);
    assert!(query(&stage, &sources).mesh("mesh").is_some());
    assert!(matches!(
        prepare(1, None),
        Err(CanvasRenderError::SceneBufferCapacityExceeded { max_bytes: 1, .. })
    ));
    // 相同数额若被明确声明为联合额度，逻辑容量已耗尽，必须拒绝索引候选。
    assert!(matches!(
        prepare(4096, Some(retained)),
        Err(CanvasRenderError::SceneBufferCapacityExceeded { max_bytes: 0, .. })
    ));
    let joint = prepare(4096, Some(retained + 4096)).unwrap();
    assert_eq!(joint.capacity_bytes(), stage.capacity_bytes());
    assert_eq!(joint.entries.len(), 1);
    // 失败候选没有移除同版成功索引；两种合同都没有绕过本阶段的有限额度。
    assert!(query(&stage, &sources).mesh("mesh").is_some());
}
