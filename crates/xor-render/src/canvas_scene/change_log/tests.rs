use super::*;

#[test]
fn explicit_zero_layer_wins_and_unrelated_updates_do_not_erase_it() {
    let mut log = CanvasSceneChangeLog::default();
    let cursor = log.cursor();
    for layers in [
        crate::canvas_scene::CanvasLayerMask::ALL,
        crate::canvas_scene::CanvasLayerMask::NONE,
    ] {
        log.record_instances(vec![CanvasInstanceUpdate {
            object_id: "part".into(),
            layers: Some(layers),
            ..Default::default()
        }]);
    }
    log.record_instances(vec![CanvasInstanceUpdate {
        object_id: "part".into(),
        lighting_layers: Some(crate::canvas_scene::CanvasLayerMask::from_bits(1 << 31)),
        ..Default::default()
    }]);
    log.record_instances(vec![CanvasInstanceUpdate {
        object_id: "part".into(),
        lighting_layers: Some(crate::canvas_scene::CanvasLayerMask::NONE),
        hovered: Some(true),
        ..Default::default()
    }]);
    let CanvasSceneLogChanges::Instances(updates) = log.changes_since(cursor) else {
        panic!("增量")
    };
    assert_eq!(updates.len(), 1);
    assert_eq!(
        updates[0].layers,
        Some(crate::canvas_scene::CanvasLayerMask::NONE)
    );
    assert_eq!(updates[0].hovered, Some(true));
    assert_eq!(
        updates[0].lighting_layers,
        Some(crate::canvas_scene::CanvasLayerMask::NONE),
        "两类层分别末值合并，None字段不覆盖已提交的显式零"
    );
}

#[test]
fn readers_merge_fields_independently_and_structure_forces_resync() {
    let mut log = CanvasSceneChangeLog::default();
    log.record_full();
    let first = log.cursor();
    log.record_instances(vec![CanvasInstanceUpdate {
        object_id: "part".into(),
        position: Some([1.0; 3]),
        ..Default::default()
    }]);
    let second = log.cursor();
    log.record_instances(vec![CanvasInstanceUpdate {
        object_id: "part".into(),
        selected: Some(true),
        material_surface: Some(crate::production::RenderMaterialSurface {
            roughness: 0.2,
            ..Default::default()
        }),
        ..Default::default()
    }]);
    let CanvasSceneLogChanges::Instances(updates) = log.changes_since(first) else {
        panic!("应返回合并增量")
    };
    assert_eq!(updates.len(), 1);
    assert_eq!(updates[0].position, Some([1.0; 3]));
    assert_eq!(updates[0].selected, Some(true));
    assert_eq!(updates[0].material_surface.as_ref().unwrap().roughness, 0.2);
    let CanvasSceneLogChanges::Instances(updates) = log.changes_since(second) else {
        panic!("第二读者必须独立读取")
    };
    assert_eq!(updates[0].position, None);
    assert_eq!(updates[0].material_surface.as_ref().unwrap().roughness, 0.2);
    assert!(matches!(
        log.changes_since(log.cursor()),
        CanvasSceneLogChanges::Unchanged
    ));
    log.record_full();
    assert!(matches!(
        log.changes_since(first),
        CanvasSceneLogChanges::Resync
    ));
}

#[test]
fn overflow_and_source_switch_never_publish_partial_history() {
    let mut log = CanvasSceneChangeLog::default();
    let old = log.cursor();
    log.record_instances(
        (0..CAPACITY + 1)
            .map(|id| CanvasInstanceUpdate {
                object_id: id.to_string(),
                selected: Some(true),
                ..Default::default()
            })
            .collect(),
    );
    assert!(matches!(
        log.changes_since(old),
        CanvasSceneLogChanges::Resync
    ));
    assert!(matches!(
        log.changes_since(CanvasSceneChangeLog::default().cursor()),
        CanvasSceneLogChanges::Resync
    ));
    let old = log.cursor();
    log.revision = u64::MAX;
    log.record_full();
    assert!(matches!(
        log.changes_since(old),
        CanvasSceneLogChanges::Resync
    ));
}

#[test]
fn hover_clear_merges_without_losing_other_fields_or_reader_history() {
    let mut log = CanvasSceneChangeLog::default();
    let first = log.cursor();
    log.record_instances(vec![CanvasInstanceUpdate {
        object_id: "part".into(),
        hovered: Some(true),
        selected: Some(true),
        ..Default::default()
    }]);
    let second = log.cursor();
    log.record_instances(vec![CanvasInstanceUpdate {
        object_id: "part".into(),
        hovered: Some(false),
        position: Some([1.0, 2.0, 3.0]),
        ..Default::default()
    }]);
    for (cursor, selected) in [(first, Some(true)), (second, None)] {
        let CanvasSceneLogChanges::Instances(updates) = log.changes_since(cursor) else {
            panic!("每个读者应得到独立合并结果")
        };
        assert_eq!(updates.len(), 1);
        assert_eq!(updates[0].hovered, Some(false));
        assert_eq!(updates[0].selected, selected);
        assert_eq!(updates[0].position, Some([1.0, 2.0, 3.0]));
        assert!(updates[0].material_surface.is_none());
    }
}
