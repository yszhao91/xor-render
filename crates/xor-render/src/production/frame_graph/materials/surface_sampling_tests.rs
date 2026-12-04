//! 实际176B目录的访问/严格身份合同；旧图默认没有新增资源。
use super::super::{imports, validate, MaterialGraphLayout};
use super::MaterialGraphSurfaceSampling;
use crate::{AccessMode, RenderGraph};
use std::sync::Arc;

#[test]
fn e80_surface_sampling_graph_uses_actual_owner_and_rejects_invalid_identity_or_content() {
    let mut words = [0; 44];
    words[..6].fill(1.0_f32.to_bits());
    for i in 0..3 {
        words[8 + i * 8] = 1.0_f32.to_bits();
        words[13 + i * 8] = 1.0_f32.to_bits();
        words[32 + i * 4..36 + i * 4].copy_from_slice(&[1, 1, 1, 0]);
    }
    let owner = MaterialGraphSurfaceSampling {
        allocation_id: 71,
        logical_bytes: 176,
        content: words,
    };
    let layout = MaterialGraphLayout {
        surface_sampling: Arc::from([owner]),
        ..Default::default()
    };
    assert!(validate(&layout).is_ok());
    let mut graph = RenderGraph::new();
    let resources = imports::import(&mut graph, &layout);
    let actual = graph
        .resources()
        .find(|r| r.name == "material_surface176_scene_table_allocation_71")
        .unwrap();
    assert_eq!(actual.size, Some(176));
    assert!(!actual.transient);
    assert!(resources.hdr.contains(&(actual.id, AccessMode::Read)));
    assert!(!resources
        .shadow_mask
        .contains(&(actual.id, AccessMode::Read)));
    for bad in [
        MaterialGraphSurfaceSampling {
            allocation_id: 0,
            ..owner
        },
        MaterialGraphSurfaceSampling {
            logical_bytes: 127,
            ..owner
        },
        MaterialGraphSurfaceSampling {
            content: {
                let mut w = words;
                w[6] = 8;
                w
            },
            ..owner
        },
        MaterialGraphSurfaceSampling {
            content: {
                let mut w = words;
                w[7] = 1;
                w
            },
            ..owner
        },
        MaterialGraphSurfaceSampling {
            content: {
                let mut w = words;
                w[0] = f32::NAN.to_bits();
                w
            },
            ..owner
        },
        MaterialGraphSurfaceSampling {
            content: {
                let mut w = words;
                w[11] = 2;
                w
            },
            ..owner
        },
    ] {
        assert!(validate(&MaterialGraphLayout {
            surface_sampling: Arc::from([bad]),
            ..Default::default()
        })
        .is_err());
    }
    assert!(validate(&MaterialGraphLayout {
        surface_sampling: Arc::from([owner, owner]),
        ..Default::default()
    })
    .is_err());
    let mut old = RenderGraph::new();
    imports::import(&mut old, &Default::default());
    assert!(!old
        .resources()
        .any(|r| r.name.starts_with("material_surface176_")));
}
