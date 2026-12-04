//! 严格作者域与f64基高本地化；不允许关闭时吞掉坏参数。
use super::*;
#[test]
fn analytic_fog_artist_units_and_f64_base_localization_are_strict() {
    let good = CanvasHeightFog::default();
    good.validate().unwrap();
    let mut distance = good.clone();
    distance.height_falloff_per_m = 0.;
    distance.validate().unwrap();
    let mut large = good.clone();
    large.base_height_m = 1_000_000_000.25;
    let local = large.localized(1_000_000_000.).unwrap();
    assert_eq!(local.base_height_m, 0.25);
    assert_eq!(
        large.base_height_m, 1_000_000_000.25,
        "派生值不能修改作者世界基高"
    );
    assert!(large.localized(f64::INFINITY).is_err());
    let mut invalid = good.clone();
    invalid.color_linear[0] = f32::NAN;
    assert!(invalid.validate().is_err());
    invalid = good.clone();
    invalid.attenuation_distance_m = 0.;
    assert!(invalid.validate().is_err());
    invalid = good.clone();
    invalid.height_falloff_per_m = -1.;
    assert!(invalid.validate().is_err());
    invalid = good.clone();
    invalid.base_height_m = f64::INFINITY;
    assert!(invalid.validate().is_err());
    invalid = good.clone();
    invalid.start_distance_m = invalid.max_distance_m;
    assert!(invalid.validate().is_err());
    invalid = good.clone();
    invalid.max_opacity = 2.;
    assert!(invalid.validate().is_err());
    invalid.max_opacity = 0.;
    assert!(invalid.validate().is_ok());
    invalid.color_linear[1] = -1.;
    assert!(invalid.validate().is_err(), "opacity0也不吞掉非法作者色");
}
#[test]
fn analytic_fog_typed_serde_keeps_explicit_linear_hdr_and_rejects_private_fields() {
    let fog = CanvasHeightFog {
        color_linear: [2., 4., 8.],
        ..Default::default()
    };
    fog.validate().unwrap();
    let value = serde_json::to_value(&fog).unwrap();
    assert_eq!(
        serde_json::from_value::<CanvasHeightFog>(value.clone()).unwrap(),
        fog
    );
    let mut extra = value;
    extra["volumetric"] = serde_json::json!(true);
    assert!(serde_json::from_value::<CanvasHeightFog>(extra).is_err());
}

#[test]
fn analytic_fog_world_scene_uses_same_origin_precision_and_none_json_is_old_shape() {
    use crate::canvas_world::{CanvasWorldFrame, CanvasWorldSceneSnapshot};
    let old = serde_json::to_value(crate::canvas_scene::CanvasSceneEnvironment::default()).unwrap();
    assert!(old.get("fog").is_none());
    let mut world = CanvasWorldSceneSnapshot::default();
    world.environment.fog = Some(CanvasHeightFog {
        base_height_m: 1000000000.25,
        ..Default::default()
    });
    let original = world.clone();
    let localized = CanvasWorldFrame::new([0., 1000000000., 0.], 0.001)
        .unwrap()
        .localize(&world)
        .unwrap();
    assert_eq!(localized.environment.fog.unwrap().base_height_m, 0.25);
    assert_eq!(world, original);
    assert!(
        CanvasWorldFrame::default().localize(&world).is_err(),
        "原框架精度门不能被雾绕过"
    );
}
