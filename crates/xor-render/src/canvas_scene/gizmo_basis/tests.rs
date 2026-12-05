use super::*;

#[test]
fn rendered_axis_and_instance_matrix_share_author_basis_without_scaling_angles() {
    let h = std::f32::consts::FRAC_1_SQRT_2;
    let basis = CanvasGizmoBasis {
        rotation_xyzw: [0., 0., h, h],
        units_per_author_unit: 0.01,
    };
    basis.validate().unwrap();
    let direction = basis.axis_direction(CanvasGizmoAxis::X);
    for (actual, expected) in direction.into_iter().zip([0., 1., 0.]) {
        assert!((actual - expected).abs() < 1e-6);
    }
    let point = basis.transform([4., 5., 6.]) * rcmg_game::Vec4::new(1., 0., 0., 1.);
    assert!((point.x - 4.).abs() < 1e-6 && (point.y - 6.).abs() < 1e-6);
    assert_eq!(point.z, 6.);
    assert_eq!(basis.author_distance(1.), Some(100.));
    assert_eq!(basis.author_distance(-0.5), Some(-50.));
}

#[test]
fn invalid_explicit_basis_is_rejected_and_default_keeps_legacy_snapshot() {
    for basis in [
        CanvasGizmoBasis {
            rotation_xyzw: [0.; 4],
            ..Default::default()
        },
        CanvasGizmoBasis {
            rotation_xyzw: [0., 0., 0., 2.],
            ..Default::default()
        },
        CanvasGizmoBasis {
            units_per_author_unit: 0.,
            ..Default::default()
        },
        CanvasGizmoBasis {
            units_per_author_unit: f64::NAN,
            ..Default::default()
        },
    ] {
        assert!(basis.validate().is_err());
    }
    let object =
        super::super::CanvasSceneObject::new("local", super::super::CanvasSceneShape::Cube);
    let value = serde_json::to_value(&object).unwrap();
    assert!(value.get("gizmo_basis").is_none());
    let restored: super::super::CanvasSceneObject = serde_json::from_value(value).unwrap();
    assert_eq!(restored.gizmo_basis, CanvasGizmoBasis::default());
}
