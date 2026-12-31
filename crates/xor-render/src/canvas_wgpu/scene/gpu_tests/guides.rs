//! 在同一生产渲染器上切换手柄，并比对无辅助层的主图和游戏输出。
use super::{scene_msaa::fixture::*, *};
use crate::{canvas::RenderViewCamera, canvas_scene::*, production::SceneMsaaMode};
const SIZE: [u32; 2] = [960, 576];
fn camera(position: [f32; 3], target: [f32; 3]) -> CanvasSceneCamera {
    CanvasSceneCamera {
        position,
        rotation_degrees: [0.; 3],
        target: Some(target),
        up: Some([0., 1., 0.]),
        projection: CanvasProjection::Perspective {
            vertical_fov_degrees: 47.,
            near: 0.05,
            far: 500.,
        },
        cull_mask: CanvasLayerMask::ALL,
    }
}
fn scene() -> CanvasSceneSnapshot {
    let mut cube = CanvasSceneObject::new("pivot", CanvasSceneShape::Cube);
    cube.selected = true;
    cube.position = [0., 0.55, 0.];
    cube.scale = [0.55; 3];
    cube.material.inline_surface.base_color = [0.20, 0.36, 0.52, 1.];
    let mut scene = CanvasSceneSnapshot {
        objects: vec![cube],
        camera: Some(camera([-3.25, 1.05, 1.25], [-1.45, 0.8, 1.0])),
        ..Default::default()
    };
    for (name, kind, position) in [
        ("sun", CanvasLightKind::Directional, [-2.65, 2.3, -0.85]),
        ("bulb", CanvasLightKind::Point, [2.1, 1.85, -1.6]),
        ("spot", CanvasLightKind::Spot, [3.05, 1.75, 0.25]),
    ] {
        let mut light = CanvasSceneLight::new(name, kind);
        light.position = position;
        light.range = 2.3;
        if kind == CanvasLightKind::Spot {
            light.direction = [-0.22, -1., 0.12];
            light.spot_outer_angle_degrees = 18.;
        }
        scene.lights.push(light);
    }
    scene
}
#[test]
#[ignore = "真实 GPU 编辑视图、游戏隔离和深度验证"]
fn editor_guides_production_frames() {
    let ctx = context();
    for aa in [SceneMsaaMode::Disabled, SceneMsaaMode::Msaa4x] {
        let mut renderer =
            WgpuCanvasRenderer::try_with_context(&ctx, FORMAT, 1, config(aa, u64::MAX)).unwrap();
        renderer.set_scene(&scene());
        renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
        let mut req = request(
            "guides",
            PhysicalCanvasRect::new(0, 0, SIZE[0], SIZE[1]),
            RenderCanvasProfile::Scene3D,
        );
        req.view_camera = Some(RenderViewCamera {
            camera: camera([4., 3.7, 7.], [0., 0.65, 0.]),
            cut_revision: 1,
            visibility_distance: Default::default(),
        });
        let draw = |r: &mut WgpuCanvasRenderer, req: &RenderCanvasRequest| {
            encode(r, &ctx, SIZE, std::slice::from_ref(req), 1, true, true)
                .unwrap()
                .submit(&ctx)
        };
        let base = draw(&mut renderer, &req);
        for (name, mode) in [
            ("move", CanvasGizmoMode::Move),
            ("rotate", CanvasGizmoMode::Rotate),
            ("scale", CanvasGizmoMode::Scale),
            ("grid", CanvasGizmoMode::Hidden),
        ] {
            renderer.set_editor_guides(Some(mode), true, mode != CanvasGizmoMode::Hidden);
            let cap = draw(&mut renderer, &req);
            assert!(cap.hdr == base.hdr, "辅助层不能修改 HDR");
            assert!(cap.output != base.output);
            if aa == SceneMsaaMode::Disabled {
                super::image::save(name, "rgba", &cap.output);
            }
            if mode == CanvasGizmoMode::Hidden {
                let center = (310 * 960 + 480) * 4;
                assert_eq!(
                    &base.output[center..center + 4],
                    &cap.output[center..center + 4]
                );
            }
        }
        renderer.set_editor_guides(Some(CanvasGizmoMode::Move), true, true);
        let selected = CanvasEditorGuideSelection {
            entity_id: "bulb".into(),
            camera: None,
            colliders: vec![CanvasColliderGuide {
                center: [0., 0.55, 0.],
                rotation_degrees: [0., 32., 12.],
                shape: CanvasColliderGuideShape::Capsule {
                    radius: 0.28,
                    half_height: 0.35,
                },
                sensor: false,
            }],
            attachment: Some([[0., 0.55, 0.], [1.4, 1., 0.2]]),
            editable: true,
            metres_per_author_unit: 1.,
        };
        renderer.set_editor_guide_selection(
            CanvasGizmoSpace::Local,
            Some(std::sync::Arc::new(selected)),
        );
        let edited = draw(&mut renderer, &req);
        assert!(edited.hdr == base.hdr && edited.output != base.output);
        assert_eq!(renderer.editor_guide_geometry()[..2], [1, 1]);
        let (id, handles) = renderer.editor_guide_handles();
        assert_eq!(id, Some("bulb"));
        let handle = *handles
            .iter()
            .find(|h| h.property == CanvasGuideProperty::LightRange)
            .unwrap();
        check_range_drag(&mut renderer, req.clone(), &handle);
        if aa == SceneMsaaMode::Disabled {
            super::image::save("component-guides", "rgba", &edited.output);
        }
        let mut top = req.clone();
        let mut ortho = camera([0., 8., 0.], [0.; 3]);
        ortho.up = Some([0., 0., -1.]);
        ortho.projection = CanvasProjection::Orthographic {
            vertical_size: 6.,
            near: 0.1,
            far: 100.,
        };
        top.view_camera.as_mut().unwrap().camera = ortho;
        renderer.set_editor_guide_selection(CanvasGizmoSpace::World, None);
        renderer.set_editor_guides(Some(CanvasGizmoMode::Hidden), true, false);
        let above = draw(&mut renderer, &top);
        renderer.set_editor_guides(None, false, false);
        let bare = draw(&mut renderer, &top);
        assert!(above.output != bare.output && above.hdr == bare.hdr);
        for row in 270..306 {
            let first = (row * 960 + 464) * 4;
            assert_eq!(
                &above.output[first..first + 128],
                &bare.output[first..first + 128],
                "十字网格应被立方体遮挡"
            );
        }
        req.profile = RenderCanvasProfile::Game;
        renderer.set_editor_guides(Some(CanvasGizmoMode::Rotate), true, true);
        let game = draw(&mut renderer, &req);
        renderer.set_editor_guides(None, false, false);
        assert!(game.output == draw(&mut renderer, &req).output);
        check_turn(&mut renderer, top.clone());
        check_new_controls(&mut renderer, top);
    }
}

fn check_new_controls(renderer: &mut WgpuCanvasRenderer, mut req: RenderCanvasRequest) {
    use crate::canvas::{CanvasPointerButton, CanvasPointerInput, CanvasPointerPhase as Phase};
    let event = |phase, x: f32, y: f32| CanvasPointerInput {
        phase,
        button: Some(CanvasPointerButton::Left),
        normalized_x: x / 960.,
        normalized_y: y / 576.,
        delta_x: 0.,
        delta_y: 0.,
        modifiers: Default::default(),
    };
    renderer.set_editor_guides(Some(CanvasGizmoMode::Move), true, true);
    // 俯视中 +Z 向屏幕下方。只发送 Down/Up，验证事件合并后仍交付末端增量。
    let result = renderer
        .handle_view_pointer_inputs(
            &mut req,
            &[event(Phase::Down, 510., 318.), event(Phase::Up, 534., 330.)],
        )
        .unwrap();
    let [begin, preview, commit] = result.gizmo_interactions.as_slice() else {
        panic!("缺少平移事务阶段");
    };
    assert_eq!(begin.axis, CanvasGizmoAxis::Z);
    assert_eq!(preview.phase, CanvasGizmoPhase::Preview);
    assert_eq!(commit.phase, CanvasGizmoPhase::Commit);
    let CanvasGizmoCoupling::Plane { axis, amount } = commit.coupling else {
        panic!("缺少平移第二轴")
    };
    assert_eq!(axis, CanvasGizmoAxis::X);
    assert!((amount - 0.25).abs() < 1.0e-4 && (commit.amount - 0.125).abs() < 1.0e-4);

    let cut = req.view_camera.unwrap().cut_revision;
    // 俯视时 X 正端仍是右方按钮。Up 后的合成 Click 不再选择实体。
    let result = renderer
        .handle_view_pointer_inputs(
            &mut req,
            &[
                event(Phase::Down, 934., 512.),
                event(Phase::Up, 934., 512.),
                event(Phase::Click, 934., 512.),
            ],
        )
        .unwrap();
    assert!(
        result.camera_changed
            && !result.selection_requested
            && result.gizmo_interactions.is_empty()
    );
    assert_eq!(req.view_camera.unwrap().cut_revision, cut + 1);
    let pose = req.view_camera.unwrap().camera;
    assert!(pose.position[0] > 0. && pose.position[1].abs() < 1.0e-5);
    assert_eq!(pose.target, Some([0.; 3]));
}

// 用窗口实际入口拖动俯视图的 Y 环，穿过预览与提交事务。
fn check_turn(renderer: &mut WgpuCanvasRenderer, mut req: RenderCanvasRequest) {
    use crate::canvas::{CanvasPointerButton, CanvasPointerInput, CanvasPointerPhase as Phase};
    let event = |phase, x: f32, y: f32| CanvasPointerInput {
        phase,
        button: Some(CanvasPointerButton::Left),
        normalized_x: 0.5 + x / 960.,
        normalized_y: 0.5 + y / 576.,
        delta_x: 0.,
        delta_y: 0.,
        modifiers: Default::default(),
    };
    renderer.set_editor_guides(Some(CanvasGizmoMode::Rotate), true, true);
    let result = renderer
        .handle_view_pointer_inputs(
            &mut req,
            &[
                event(Phase::Down, 60., -80.),
                event(Phase::Move, -80., -60.),
                event(Phase::Up, -80., -60.),
            ],
        )
        .unwrap();
    let edits = result.gizmo_interactions;
    assert_eq!(edits.len(), 3);
    assert_eq!(edits[0].axis, CanvasGizmoAxis::Y);
    assert_eq!(edits[2].phase, CanvasGizmoPhase::Commit);
    assert!((edits[2].amount - 90.).abs() < 0.02);
}

// 每个事件经单独的视口请求交付，验证测量参数跨帧保持。
fn check_range_drag(
    renderer: &mut WgpuCanvasRenderer,
    mut request: RenderCanvasRequest,
    handle: &CanvasGuideHandleObservation,
) {
    use crate::canvas::{CanvasPointerButton, CanvasPointerInput, CanvasPointerPhase as Phase};
    let [x, y] = handle.normalized;
    let [dx, dy] = handle.drag_direction;
    for (phase, expected, travel) in [
        (Phase::Down, CanvasGizmoPhase::Begin, 0.),
        (Phase::Move, CanvasGizmoPhase::Preview, 14.),
        (Phase::Up, CanvasGizmoPhase::Commit, 14.),
    ] {
        let outcome = renderer
            .handle_view_pointer_inputs(
                &mut request,
                &[CanvasPointerInput {
                    phase,
                    button: Some(CanvasPointerButton::Left),
                    normalized_x: x + travel * dx / SIZE[0] as f32,
                    normalized_y: y + travel * dy / SIZE[1] as f32,
                    delta_x: 0.,
                    delta_y: 0.,
                    modifiers: Default::default(),
                }],
            )
            .unwrap();
        assert_eq!(outcome.gizmo_interactions.len(), 1, "{phase:?}");
        let change = &outcome.gizmo_interactions[0];
        assert_eq!(change.phase, expected);
        assert_eq!(
            change.coupling,
            CanvasGizmoCoupling::Property(CanvasGuideProperty::LightRange)
        );
        if travel > 0. {
            assert!(change.amount.abs() > 1e-5);
        }
    }
}
