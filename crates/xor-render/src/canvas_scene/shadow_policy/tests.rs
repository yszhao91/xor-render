//! 新政策默认兼容、严格作者名与多消费者末值日志合同。
use super::*;
use crate::canvas_scene::{
    CanvasInstanceUpdate, CanvasSceneChangeLog, CanvasSceneLogChanges, CanvasSceneObject,
    CanvasSceneShape,
};

#[test]
fn author_policy_defaults_and_log_last_values_keep_legacy_visibility() {
    let object = CanvasSceneObject::new("part", CanvasSceneShape::Cube);
    let mut json = serde_json::to_value(&object).unwrap();
    json.as_object_mut().unwrap().remove("shadow_caster_policy");
    let restored: CanvasSceneObject = serde_json::from_value(json).unwrap();
    assert_eq!(restored, object, "旧场景缺字段仍保留默认可见性政策");
    for (policy, name, flags) in [
        (CanvasShadowCasterPolicy::CameraVisible, "camera_visible", 0),
        (
            CanvasShadowCasterPolicy::IgnoreCameraLayers,
            "ignore_camera_layers",
            2,
        ),
        (
            CanvasShadowCasterPolicy::CastWhenHidden,
            "cast_when_hidden",
            6,
        ),
    ] {
        assert_eq!(name.parse::<CanvasShadowCasterPolicy>().unwrap(), policy);
        assert_eq!(policy.as_str(), name);
        assert_eq!(serde_json::to_value(policy).unwrap(), name);
        assert_eq!(policy.metadata_flags(true), flags);
        assert_eq!(policy.metadata_flags(false), flags | 1);
        assert!(!policy.keeps_geometry(false, false, true));
        assert!(!policy.keeps_geometry(false, true, false));
        assert_eq!(policy.keeps_geometry(false, true, true), flags == 6);
    }
    assert!("CastWhenHidden"
        .parse::<CanvasShadowCasterPolicy>()
        .is_err());
    assert!(serde_json::from_str::<CanvasShadowCasterPolicy>("\"unknown\"").is_err());
    let mut log = CanvasSceneChangeLog::default();
    let cursor = log.cursor();
    for policy in [
        CanvasShadowCasterPolicy::CastWhenHidden,
        CanvasShadowCasterPolicy::CameraVisible,
    ] {
        log.record_instances(vec![CanvasInstanceUpdate {
            object_id: object.id.clone(),
            shadow_caster_policy: Some(policy),
            ..Default::default()
        }]);
    }
    for _ in 0..2 {
        let CanvasSceneLogChanges::Instances(updates) = log.changes_since(cursor) else {
            panic!()
        };
        assert_eq!(updates.len(), 1);
        assert_eq!(
            updates[0].shadow_caster_policy,
            Some(CanvasShadowCasterPolicy::CameraVisible)
        );
    }
}
