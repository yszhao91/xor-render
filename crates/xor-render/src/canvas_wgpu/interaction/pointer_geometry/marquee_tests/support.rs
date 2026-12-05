//! 真实控制器批次夹具；相机参数来自before0冻结control，不连接设备或App。
use super::*;

pub(super) fn camera() -> OrbitCamera {
    let mut camera = OrbitCamera::default();
    camera.apply_scene_camera(CanvasSceneCamera {
        position: [1.000_144_8, 0.249_921_47, 5_889.356_4],
        rotation_degrees: [0.; 3],
        target: Some([1.000_144_8, 0.249_921_47, 2.5]),
        up: Some([0., 1., 0.]),
        projection: CanvasProjection::Orthographic {
            vertical_size: 9.536_665,
            near: 0.05,
            far: 11_161.609,
        },
        cull_mask: CanvasLayerMask::default_camera(),
    });
    camera
}

pub(super) fn view(size: [u32; 2]) -> RenderCanvasRequest {
    RenderCanvasRequest {
        id: "physical-selection-band".into(),
        rect: PhysicalCanvasRect::new(620, 180, size[0], size[1]),
        profile: RenderCanvasProfile::Cad,
        clear_color: [0.; 4],
        auxiliary_outputs: Default::default(),
        view_camera: None,
    }
}

pub(super) fn input(phase: CanvasPointerPhase, point: [f32; 2]) -> CanvasPointerInput {
    CanvasPointerInput {
        phase,
        button: Some(CanvasPointerButton::Left),
        normalized_x: point[0],
        normalized_y: point[1],
        delta_x: 0.,
        delta_y: 0.,
        modifiers: Default::default(),
    }
}

pub(super) fn dispatch(
    controller: &mut SceneInteractionController,
    units: PointerGeometry<'_>,
    inputs: &[CanvasPointerInput],
) -> CanvasInputOutcome {
    dispatch_mode(controller, units, inputs, mode())
}

pub(super) fn dispatch_mode(
    controller: &mut SceneInteractionController,
    units: PointerGeometry<'_>,
    inputs: &[CanvasPointerInput],
    mode: CanvasInteractionMode,
) -> CanvasInputOutcome {
    controller.handle_inputs_with_geometry(
        &mut camera(),
        &CanvasSceneSnapshot::default(),
        (CanvasGizmoMode::Hidden, mode),
        inputs,
        units,
    )
}

pub(super) fn mode() -> CanvasInteractionMode {
    CanvasInteractionMode::SelectOnWorkplane {
        origin: [0.; 3],
        normal: [0., 0., 1.],
    }
}

pub(super) fn assert_bounds(corners: [[f32; 2]; 4], size: [u32; 2]) {
    assert_eq!(corners[1], [corners[2][0], corners[0][1]]);
    assert_eq!(corners[3], [corners[0][0], corners[2][1]]);
    for (axis, extent) in size.into_iter().enumerate() {
        let values = [corners[0][axis], corners[2][axis]].map(f64::from);
        assert!(values.iter().all(|v| (0. ..=1.).contains(v)));
        assert!((values[1] - values[0]).abs() * f64::from(extent) >= 1.);
    }
}

pub(super) fn assert_rays(outcome: &CanvasInputOutcome, corners: [[f32; 2]; 4], aspect: f32) {
    let rays = outcome.selection_volume_rays.expect("真实框选输出");
    let expected = corners.map(|point| {
        let (ray, maximum_distance) = camera().ray_segment(point, aspect);
        CanvasSelectionRay {
            origin: [ray.origin.x, ray.origin.y, ray.origin.z],
            direction: [ray.direction.x, ray.direction.y, ray.direction.z],
            maximum_distance,
        }
    });
    assert_eq!(
        rays, expected,
        "沿同一相机原ray_segment，不改最大距或另造世界框"
    );
    let near = rays.map(|ray| ray.origin);
    for (i, ray) in rays.iter().enumerate() {
        assert!(ray.maximum_distance.is_finite() && ray.maximum_distance > 0.);
        assert!(
            ray.origin
                .iter()
                .chain(&ray.direction)
                .all(|v| v.is_finite())
        );
        for previous in &near[..i] {
            assert_ne!(ray.origin, *previous, "窄轴也不能产生重复近平面corner");
        }
    }
    let projected = corners
        .map(|point| project_workplane(camera(), point, aspect, [0.; 3], [0., 0., 1.]).unwrap());
    assert_eq!(outcome.selection_workplane_quad, Some(projected));
}
