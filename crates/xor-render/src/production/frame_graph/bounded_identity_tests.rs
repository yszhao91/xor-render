//! 源版本和参数COW身份独立；图值不拥有GPU资源、不替代真实Copy/replay证明。
use super::*;

fn idle() -> EnvironmentBatchGraphPlan {
    EnvironmentBatchGraphPlan {
        device_epoch: 7,
        active_version_id: 10,
        active_parameters_allocation_id: Some(23),
        candidate_generation: 0,
        batch_id: 0,
        scope: EnvironmentBatchScope::Idle,
        accesses: Vec::new(),
    }
}

fn active_names(plan: &EnvironmentBatchGraphPlan) -> Vec<String> {
    let mut graph = crate::RenderGraph::new();
    bounded::attach(&mut graph, &mut Vec::new(), plan);
    let mut names: Vec<_> = graph
        .resources()
        .map(|resource| resource.name.clone())
        .collect();
    names.sort();
    names
}

fn expected_active_names(version: u64, parameters: u64) -> Vec<String> {
    let mut names = ["diffuse", "prefilter", "dfg"]
        .map(|role| format!("environment_active_e7_v{version}_{role}"))
        .to_vec();
    // HDR 天空读取自己的 source cube；版本0与 diffuse 共用黑bank，不重复身份。
    if version != 0 {
        names.push(format!("environment_active_e7_v{version}_source_cube"));
    }
    names.push(format!(
        "environment_active_e7_v{version}_parameters_a{parameters}"
    ));
    names.sort();
    names
}

#[test]
fn source_and_fallback_parameter_cow_change_only_parameter_identity() {
    for version in [0, 10] {
        let mut original = idle();
        original.active_version_id = version;
        let mut cow = original.clone();
        cow.active_parameters_allocation_id = Some(24);
        assert_ne!(cow, original, "图缓存必须观察参数allocation变更");
        assert_eq!(cow.active_version_id, original.active_version_id);
        let names = active_names(&original);
        let changed = active_names(&cow);
        assert_eq!(names, expected_active_names(version, 23));
        assert_eq!(changed, expected_active_names(version, 24));
        assert_eq!(
            names.iter().filter(|name| changed.contains(name)).count(),
            names.len() - 1,
            "参数COW不能改变包括真实天空source cube在内的纹理身份"
        );
        assert!(names.iter().any(|name| name.ends_with("parameters_a23")));
        assert!(changed.iter().any(|name| name.ends_with("parameters_a24")));
        assert_eq!(
            active_names(&original.clone()),
            names,
            "不变tuple保持稳定身份"
        );
    }
}

#[test]
fn other_epoch_is_distinct_and_missing_binding_does_not_invent_active_resources() {
    let original = idle();
    let mut other = original.clone();
    other.device_epoch += 1;
    let names = active_names(&original);
    let other_names = active_names(&other);
    assert_ne!(original, other);
    assert!(names.iter().all(|name| !other_names.contains(name)));
    other.active_parameters_allocation_id = None;
    assert!(active_names(&other).is_empty());
}
