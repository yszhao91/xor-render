//! Clean 不做更新，稳定帧保持零暂存和零阶段计时。
use super::{SceneUpdatePlan, UpdateKind};

#[test]
fn clean_scene_plan_has_no_hidden_upload_or_catalog_update() {
    let plan = SceneUpdatePlan {
        normal_updates: None,
        kind: UpdateKind::Clean,
        planning_cpu_ns: 0,
        residency_bindings: None,
    };
    assert_eq!(plan.staging_bytes(), 0);
    assert_eq!(plan.scatter_staging_bytes(), 0);
    assert_eq!(plan.planning_cpu_ns(), 0);
    assert!(!plan.changed());
    assert!(!plan.is_delta());
    assert!(!plan.updates_lighting());
    assert!(!plan.catalog_changed());
}
