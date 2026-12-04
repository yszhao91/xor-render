//! 核对实际四族分别写入和读取，关闭时持久回退仍声明真实采样。
use super::*;
use crate::AccessMode;
#[test]
fn actual_shadow_families_have_distinct_pass_access_and_reject_duplicate_owners() {
    let families = (0..4)
        .map(|slot| ShadowGraphFamily {
            name: format!("view-shadow-{slot}"),
            allocation_id: slot + 1,
            resolution: 1024,
            cascade_count: 1,
            logical_bytes: 4 * 1024 * 1024,
        })
        .collect::<Vec<_>>();
    let config = ProductionRendererConfig::default();
    let (graph, _) = super::super::assembly::build_with_scene_resources(
        config,
        EnvironmentGraphState::Legacy,
        None,
        OcclusionGraphState::Disabled,
        MeshLodGraphState::Disabled,
        &[],
        &families,
    );
    let shadow = graph
        .passes()
        .find(|pass| pass.name == "ShadowMap")
        .unwrap();
    let hdr = graph
        .passes()
        .find(|pass| pass.name == "HdrForward")
        .unwrap();
    for family in &families {
        let resource = graph
            .resources()
            .find(|resource| resource.name == family.name)
            .unwrap();
        assert_eq!(
            (resource.width, resource.height, resource.size),
            (Some(1024), Some(1024), Some(4 * 1024 * 1024))
        );
        assert!(shadow.outputs.contains(&(resource.id, AccessMode::Write)));
        assert!(hdr.inputs.contains(&(resource.id, AccessMode::Read)));
    }
    assert!(graph.topological_sort().is_ok());
    assert!(validate(&families).is_ok());
    let mut bad = families.clone();
    bad[1].allocation_id = bad[0].allocation_id;
    assert!(validate(&bad).is_err());
    bad = families.clone();
    bad[1].logical_bytes += 4;
    assert!(validate(&bad).is_err());
    let mut graph = RenderGraph::new();
    let ids = import(&mut graph, &[], false);
    let fallback = graph
        .resources()
        .find(|resource| resource.id == ids[0])
        .unwrap();
    assert_eq!(
        (
            fallback.width,
            fallback.height,
            fallback.size,
            fallback.transient
        ),
        (Some(1), Some(1), Some(4), false)
    );
}
