use super::*;
use crate::canvas_scene::{CanvasInstanceUpdate, CanvasSceneObject, CanvasSceneShape};

#[test]
fn valid_layer_then_invalid_tail_does_not_produce_partial_commit_data() {
    let scene = CanvasSceneSnapshot {
        objects: vec![CanvasSceneObject::new("a", CanvasSceneShape::Cube)],
        ..Default::default()
    };
    let original = scene.clone();
    let indices = HashMap::from([("a".into(), 0)]);
    let mut delta = CanvasInstanceDelta {
        base_revision: 8,
        revision: 9,
        updates: vec![
            CanvasInstanceUpdate {
                object_id: "a".into(),
                layers: Some(CanvasLayerMask::NONE),
                lighting_layers: Some(CanvasLayerMask::from_bits(1 << 31)),
                ..Default::default()
            },
            CanvasInstanceUpdate {
                object_id: "missing".into(),
                ..Default::default()
            },
        ],
    };
    assert!(plan(&scene, &indices, 8, &delta, false).is_err());
    assert_eq!(scene, original);
    delta.updates[1].object_id = "a".into();
    assert!(
        plan(&scene, &indices, 8, &delta, false).is_err(),
        "单事务重复ID仍拒绝"
    );
    delta.updates.pop();
    let ready = plan(&scene, &indices, 8, &delta, false).unwrap();
    assert_eq!(ready[0].layers, CanvasLayerMask::NONE);
    assert_eq!(ready[0].lighting_layers.bits(), 1 << 31);
    assert!(!ready[0].transform_changed && ready[0].pick_path.is_none());
}

#[test]
fn layer_only_preserves_revision_guards_and_finite_pose_validation() {
    let scene = CanvasSceneSnapshot {
        objects: vec![CanvasSceneObject::new("a", CanvasSceneShape::Cube)],
        ..Default::default()
    };
    let indices = HashMap::from([("a".into(), 0)]);
    let mut delta = CanvasInstanceDelta {
        base_revision: 3,
        revision: 5,
        updates: vec![CanvasInstanceUpdate {
            object_id: "a".into(),
            layers: Some(CanvasLayerMask::ALL),
            ..Default::default()
        }],
    };
    assert!(plan(&scene, &indices, 4, &delta, false).is_err());
    assert!(plan(&scene, &indices, 3, &delta, false).is_err());
    delta.revision = 4;
    delta.updates[0].position = Some([f32::NAN, 0.0, 0.0]);
    assert!(plan(&scene, &indices, 3, &delta, false).is_err());
}

#[test]
fn hidden_policy_admission_validates_new_geometry_and_failure_remains_atomic() {
    let mut object = CanvasSceneObject::new("hidden", CanvasSceneShape::Cube);
    object.visible = false;
    object.scale = [0.0, 1.0, 1.0];
    let scene = CanvasSceneSnapshot {
        objects: vec![object],
        ..Default::default()
    };
    let original = scene.clone();
    let indices = HashMap::from([("hidden".into(), 0)]);
    let mut delta = CanvasInstanceDelta {
        base_revision: 0,
        revision: 1,
        updates: vec![CanvasInstanceUpdate {
            object_id: "hidden".into(),
            shadow_caster_policy: Some(CanvasShadowCasterPolicy::CastWhenHidden),
            ..Default::default()
        }],
    };
    assert!(
        plan(&scene, &indices, 0, &delta, false).is_err(),
        "新保留隐藏几何不能借旧隐藏豁免接受奇异矩阵"
    );
    delta.updates[0].scale = Some([1.0; 3]);
    delta.updates.push(CanvasInstanceUpdate {
        object_id: "missing".into(),
        ..Default::default()
    });
    assert!(plan(&scene, &indices, 0, &delta, false).is_err());
    assert_eq!(scene, original);
    delta.updates.pop();
    let ready = plan(&scene, &indices, 0, &delta, false).unwrap();
    assert_eq!(
        ready[0].shadow_caster_policy,
        CanvasShadowCasterPolicy::CastWhenHidden
    );
    assert!(ready[0].transform_changed);
}
