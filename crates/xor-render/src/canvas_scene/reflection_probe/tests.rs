//! 作者有限域/真实逆变换组合合同；盒球投影GPU值另由实际渲染合同验证。
use super::*;
use crate::{canvas_scene::CanvasLayerMask, production::EnvironmentAssetKey};

fn probe() -> CanvasSceneReflectionProbe {
    CanvasSceneReflectionProbe::assigned_hdr(
        "room",
        EnvironmentAssetKey {
            namespace: "asset".into(),
            key: "1234567890abcdef".into(),
        },
        CanvasReflectionProbeVolume::Box {
            half_extents: [2.0, 3.0, 4.0],
        },
    )
    .unwrap()
}

#[test]
fn ind02_reflection_probe_author_domains_and_source_coordinates_are_bounded() {
    let mut value = probe();
    value.receiver_mask = CanvasLayerMask::from_bits(1 << 31);
    value.position = [3.0, -2.0, 5.0];
    value.rotation = [0.0, 0.0, 2.0, 2.0];
    let rows = value.world_to_probe_rows().unwrap();
    // 独立解析：绕Z正90度的逆变换，世界center+[1,2,3]映射[2,-1,3]。
    let point = [4.0, 0.0, 8.0, 1.0];
    for (row, expected) in rows.iter().zip([2.0, -1.0, 3.0]) {
        let actual = row.iter().zip(point).map(|(a, b)| a * b).sum::<f32>();
        assert!((actual - expected).abs() <= 4.0 * f32::EPSILON);
    }
    let world = value.clone().with_position([100_003.0_f64, -2.0, 5.0]);
    world.validate().unwrap();
    assert_eq!(world.receiver_mask.bits(), 1 << 31);
    let roundtrip: CanvasSceneReflectionProbe<f64> =
        serde_json::from_str(&serde_json::to_string(&world).unwrap()).unwrap();
    assert_eq!(roundtrip, world);
    validate_reflection_probe_directory(std::slice::from_ref(&value)).unwrap();
    assert!(validate_reflection_probe_directory(&[value.clone(), value.clone()]).is_err());
    assert!(
        validate_reflection_probe_directory(&[value.clone(), value.clone(), value.clone()])
            .is_err()
    );
    for rotation in [[0.0; 4], [0.0, f32::INFINITY, 0.0, 1.0]] {
        let mut invalid = value.clone();
        invalid.rotation = rotation;
        assert!(invalid.validate().is_err());
    }
    value.volume = CanvasReflectionProbeVolume::Sphere { radius: 2.0 };
    value.capture_offset = [0.0, 0.0, 2.0];
    assert!(value.validate().is_err());
    value.capture_offset = [0.0, 0.0, 1.0];
    value.validate().unwrap();
    value.enabled = false;
    value.asset_key = None;
    value.validate().unwrap();
    value.intensity = 65504.5;
    assert!(value.validate().is_err(), "关闭项也不能吞非法作者值");
}
