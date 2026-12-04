use super::super::{
    CanvasLayerMask, CanvasLightKind, CanvasSceneCamera, CanvasSceneLight, CanvasSceneObject,
    CanvasSceneShape,
};

#[test]
fn masks_preserve_zero_high_bit_and_reject_non_u32_json() {
    for bits in [0, 1 << 31, u32::MAX, 5] {
        let mask = CanvasLayerMask::from_bits(bits);
        assert_eq!(
            serde_json::from_str::<CanvasLayerMask>(&bits.to_string()).unwrap(),
            mask
        );
        assert_eq!(mask.bits(), bits);
    }
    for json in ["-1", "1.5", "4294967296", "\"1\""] {
        assert!(serde_json::from_str::<CanvasLayerMask>(json).is_err());
    }
    assert!(!CanvasLayerMask::NONE.intersects(CanvasLayerMask::ALL));
    assert!(CanvasLayerMask::from_bits(1 << 31).intersects(CanvasLayerMask::ALL));
}

#[test]
fn legacy_objects_and_cameras_have_distinct_defaults() {
    let object = CanvasSceneObject::new("old", CanvasSceneShape::Cube);
    let mut json = serde_json::to_value(&object).unwrap();
    json.as_object_mut().unwrap().remove("layers");
    json.as_object_mut().unwrap().remove("lighting_layers");
    let restored: CanvasSceneObject = serde_json::from_value(json).unwrap();
    assert_eq!(restored.layers, CanvasLayerMask::DEFAULT_OBJECT);
    assert_eq!(restored.lighting_layers, CanvasLayerMask::DEFAULT_OBJECT);
    let light = CanvasSceneLight::new("old-light", CanvasLightKind::Directional);
    let mut json = serde_json::to_value(&light).unwrap();
    json.as_object_mut().unwrap().remove("illumination_mask");
    json.as_object_mut().unwrap().remove("shadow_caster_mask");
    let restored: CanvasSceneLight = serde_json::from_value(json).unwrap();
    assert_eq!(restored.illumination_mask, CanvasLayerMask::ALL);
    assert_eq!(restored.shadow_caster_mask, CanvasLayerMask::ALL);
    let camera: CanvasSceneCamera = serde_json::from_str(
        r#"{"position":[0,0,1],"rotation_degrees":[0,0,0],"projection":{"Perspective":{"vertical_fov_degrees":60,"near":0.1,"far":100}}}"#,
    ).unwrap();
    assert_eq!(camera.cull_mask, CanvasLayerMask::ALL);
}

#[test]
fn authored_light_and_object_masks_round_trip_independently_and_invalid_fields_fail() {
    let mut object = CanvasSceneObject::new("part", CanvasSceneShape::Cube);
    object.layers = CanvasLayerMask::NONE;
    object.lighting_layers = CanvasLayerMask::from_bits(0x80000003);
    let mut light = CanvasSceneLight::new("sun", CanvasLightKind::Directional);
    light.illumination_mask = CanvasLayerMask::NONE;
    light.shadow_caster_mask = CanvasLayerMask::from_bits(1 << 31);
    assert_eq!(
        serde_json::from_slice::<CanvasSceneObject>(&serde_json::to_vec(&object).unwrap()).unwrap(),
        object
    );
    assert_eq!(
        serde_json::from_slice::<CanvasSceneLight>(&serde_json::to_vec(&light).unwrap()).unwrap(),
        light
    );
    for field in ["illumination_mask", "shadow_caster_mask"] {
        let mut json = serde_json::to_value(&light).unwrap();
        json[field] = serde_json::json!(-1);
        assert!(serde_json::from_value::<CanvasSceneLight>(json).is_err());
    }
    let mut json = serde_json::to_value(&object).unwrap();
    json["lighting_layers"] = serde_json::json!(4294967296u64);
    assert!(serde_json::from_value::<CanvasSceneObject>(json).is_err());
}
