//! 环境和实例共享日志但两个窗口独立消费；不把纯环境变化升级为对象重建。
use super::*;
use crate::canvas_scene::{CanvasSceneEnvironment, EnvironmentMode};

fn input(intensity: f32) -> CanvasSceneEnvironmentUpdate {
    CanvasSceneEnvironmentUpdate {
        environment: CanvasSceneEnvironment {
            mode: EnvironmentMode::Disabled,
            intensity,
            ..Default::default()
        },
    }
}

#[test]
fn mixed_updates_merge_last_environment_with_independent_window_cursors() {
    let mut log = CanvasSceneChangeLog::default();
    let first = log.cursor();
    log.record_environment(input(2.0));
    let second = log.cursor();
    log.record_instances(vec![CanvasInstanceUpdate {
        object_id: "part".into(),
        selected: Some(true),
        ..Default::default()
    }]);
    log.record_environment(input(3.0));
    for cursor in [first, second] {
        let CanvasSceneLogChanges::Incremental {
            instances,
            environment,
        } = log.changes_since(cursor)
        else {
            panic!("两个窗口均须收到混合批次")
        };
        assert_eq!(instances.len(), 1);
        assert_eq!(instances[0].selected, Some(true));
        assert_eq!(environment.unwrap().environment.intensity, 3.0);
    }
    assert!(matches!(
        log.changes_since(log.cursor()),
        CanvasSceneLogChanges::Unchanged
    ));
    log.record_environment(input(4.0));
    let CanvasSceneLogChanges::Incremental {
        instances,
        environment,
    } = log.changes_since(CanvasSceneCursor {
        revision: 3,
        ..first
    })
    else {
        panic!("应为独立环境增量")
    };
    assert!(instances.is_empty());
    assert_eq!(environment.unwrap().environment.intensity, 4.0);
}

#[test]
fn environment_only_snapshot_change_does_not_mark_mesh_lights_or_camera() {
    let current = crate::canvas_scene::CanvasSceneSnapshot::default();
    let mut next = current.clone();
    next.environment = input(2.0).environment;
    assert_eq!(
        current.changes_to(&next),
        crate::canvas_scene::CanvasSceneChanges {
            environment: true,
            ..Default::default()
        }
    );
    let old: crate::canvas_scene::CanvasSceneSnapshot =
        serde_json::from_str(r#"{"objects":[],"lights":[],"camera":null}"#).unwrap();
    assert_eq!(old.environment, CanvasSceneEnvironment::default());
}
