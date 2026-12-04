//! 原子安装的纯事务合同：碰撞/数值/修订拒绝不能生成可提交计划。
use super::*;
use crate::canvas_scene::EnvironmentMode;
use xor_asset::{EnvironmentMetadata, EnvironmentPayload};

fn source(revision: u64, value: f32) -> RenderEnvironmentAsset {
    RenderEnvironmentAsset::from_payload(
        "async",
        "sky",
        revision,
        EnvironmentPayload::from_rgba32f(
            2,
            1,
            vec![[value, value, value, 1.0]; 2].into(),
            EnvironmentMetadata::default(),
        )
        .unwrap(),
    )
    .unwrap()
}

fn input(asset: &RenderEnvironmentAsset) -> CanvasSceneEnvironment {
    CanvasSceneEnvironment {
        mode: EnvironmentMode::HdrIbl,
        asset_key: Some(asset.asset_key().clone()),
        ..Default::default()
    }
}

#[test]
fn complete_catalog_and_latest_scalar_are_one_installation() {
    let a = source(1, 1.0);
    let b = source(2, 2.0);
    let old = input(&a);
    let mut latest = input(&b);
    latest.intensity = 3.0;
    latest.rotation_xyzw = [0.0, 1.0, 0.0, 1.0];
    let plan = plan_installation(&[a], &old, 17, &b, &latest)
        .unwrap()
        .unwrap();
    assert_eq!(plan.revision, 18);
    assert!(plan.source_changed);
    assert_eq!(plan.assets, [b]);
    assert_eq!(plan.input, latest.validate().unwrap());
}

#[test]
fn scalar_only_reuses_existing_physical_source_and_same_input_has_no_commit() {
    let a = source(1, 1.0);
    let duplicate = source(1, 1.0);
    assert_ne!(a.rgba16f_le().as_ptr(), duplicate.rgba16f_le().as_ptr());
    let old = input(&a);
    assert!(
        plan_installation(std::slice::from_ref(&a), &old, u64::MAX, &duplicate, &old)
            .unwrap()
            .is_none()
    );
    let mut latest = old.clone();
    latest.intensity = 2.0;
    let plan = plan_installation(std::slice::from_ref(&a), &old, 3, &duplicate, &latest)
        .unwrap()
        .unwrap();
    assert!(!plan.source_changed);
    assert_eq!(
        plan.assets[0].rgba16f_le().as_ptr(),
        a.rgba16f_le().as_ptr()
    );
}

#[test]
fn collision_invalid_scalar_key_and_revision_reject_before_commit() {
    let a = source(1, 1.0);
    let b = source(1, 2.0);
    let old = input(&a);
    assert!(matches!(
        plan_installation(std::slice::from_ref(&a), &old, 0, &b, &old),
        Err(CanvasRenderError::EnvironmentIdentityCollision)
    ));
    let mut invalid = old.clone();
    invalid.intensity = f32::NAN;
    assert!(plan_installation(std::slice::from_ref(&a), &old, 0, &a, &invalid).is_err());
    invalid = old.clone();
    invalid.asset_key.as_mut().unwrap().key = "different".into();
    assert!(plan_installation(std::slice::from_ref(&a), &old, 0, &a, &invalid).is_err());
    invalid = old.clone();
    invalid.intensity = 2.0;
    assert!(plan_installation(std::slice::from_ref(&a), &old, u64::MAX, &a, &invalid).is_err());
    assert_eq!(a.content_id(), source(1, 1.0).content_id());
}
