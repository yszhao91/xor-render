//! 在正交、透视以及局部基底下检查实际屏幕手柄。
use super::*;
use crate::canvas_scene::{
    CanvasGizmoAxis as Axis, CanvasLayerMask, CanvasProjection, CanvasSceneCamera,
    CanvasSceneObject, CanvasSceneShape,
};
use crate::canvas_wgpu::views::ViewCamera;
use layout::Layout;
fn front(projection: CanvasProjection) -> ViewCamera {
    ViewCamera::from_scene(
        CanvasSceneCamera {
            position: [0., 0., 10.],
            target: Some([0.; 3]),
            up: Some([0., 1., 0.]),
            rotation_degrees: [0.; 3],
            cull_mask: CanvasLayerMask::ALL,
            projection,
        },
        [1200, 600],
    )
    .unwrap()
}
fn point(x: f32, y: f32) -> [f32; 2] {
    [0.5 + x / 1200., 0.5 + y / 600.]
}
#[test]
fn guide_hit_and_angle_share_the_projected_ring() {
    let o = CanvasSceneObject::new("pivot", CanvasSceneShape::Cube);
    for proj in [
        CanvasProjection::Perspective {
            vertical_fov_degrees: 60.,
            near: 0.1,
            far: 200.,
        },
        CanvasProjection::Orthographic {
            vertical_size: 12.,
            near: 0.1,
            far: 200.,
        },
    ] {
        let g = Layout::new(front(proj), &o, 2., 600.).unwrap();
        let start = point(60., -80.);
        let end = point(-80., -60.);
        assert_eq!(
            g.handle(CanvasGizmoMode::Rotate, start),
            Some((Axis::Z, Default::default()))
        );
        assert_eq!(g.handle(CanvasGizmoMode::Move, start), None);
        for last in [0., 360.] {
            let turn = g
                .amount(&o, Axis::Z, CanvasGizmoMode::Rotate, start, end, last)
                .unwrap();
            assert!((turn - last - 90.).abs() < 0.01);
        }
        assert_eq!(
            g.handle(CanvasGizmoMode::Scale, point(100., 0.)),
            Some((Axis::X, Default::default()))
        );
        assert_eq!(g.handle(CanvasGizmoMode::Move, point(0., 0.)), None);
    }
}
#[test]
fn guide_basis_retains_author_length_and_scale() {
    let mut o = CanvasSceneObject::new("pivot", CanvasSceneShape::Cube);
    let h = std::f32::consts::FRAC_1_SQRT_2;
    o.gizmo_basis.rotation_xyzw = [0., 0., h, h];
    o.gizmo_basis.units_per_author_unit = 0.01;
    let g = Layout::new(
        front(CanvasProjection::Orthographic {
            vertical_size: 12.,
            near: 0.1,
            far: 200.,
        }),
        &o,
        2.,
        600.,
    )
    .unwrap();
    let start = point(0., -50.);
    let end = point(0., -100.);
    assert_eq!(
        g.handle(CanvasGizmoMode::Move, start),
        Some((Axis::X, Default::default()))
    );
    let amount = |mode| g.amount(&o, Axis::X, mode, start, end, 0.).unwrap();
    assert!((amount(CanvasGizmoMode::Move) - 100.).abs() < 0.01);
    assert!((amount(CanvasGizmoMode::Scale) - 0.5).abs() < 1e-5);
}

#[test]
fn planar_handle_carries_two_author_lengths_and_uniform_pad_is_distinct() {
    use crate::canvas_scene::CanvasGizmoCoupling as Coupling;
    let o = CanvasSceneObject::new("pivot", CanvasSceneShape::Cube);
    let camera = front(CanvasProjection::Orthographic {
        vertical_size: 12.,
        near: 0.1,
        far: 200.,
    });
    let g = Layout::new(camera, &o, 2., 600.).unwrap();
    assert!(g.plane(0).is_none() && g.plane(1).is_none());
    let start = point(30., -30.);
    let (axis, coupling) = g.handle(CanvasGizmoMode::Move, start).unwrap();
    assert_eq!(
        (axis, coupling),
        (
            Axis::X,
            Coupling::Plane {
                axis: Axis::Y,
                amount: 0.
            }
        )
    );
    let (a, Coupling::Plane { amount: b, .. }) = g
        .coupled_amount(
            &o,
            axis,
            CanvasGizmoMode::Move,
            coupling,
            [start, point(50., -20.)],
            0.,
        )
        .unwrap()
    else {
        panic!("缺少第二轴")
    };
    assert!((a - 0.4).abs() < 1.0e-5 && (b + 0.2).abs() < 1.0e-5);
    let center = point(0., 0.);
    assert_eq!(
        g.handle(CanvasGizmoMode::Scale, center),
        Some((Axis::X, Coupling::UniformScale))
    );
    let (amount, _) = g
        .coupled_amount(
            &o,
            Axis::X,
            CanvasGizmoMode::Scale,
            Coupling::UniformScale,
            [center, point(70.71068, -70.71068)],
            0.,
        )
        .unwrap();
    assert!((amount - 1.).abs() < 1.0e-5);
}
