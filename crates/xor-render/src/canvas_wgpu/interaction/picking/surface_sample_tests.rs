//! 同版R6相机/显示三角与真实前景负控；不创建GPU或另写相交核。
use super::super::front_surface_target_with_sample;
use super::*;
use crate::canvas_scene::{
    CanvasInputOutcome, CanvasLayerMask, CanvasProjection, CanvasSceneCamera, CanvasSurfaceSample,
};
use crate::canvas_wgpu::views::ViewCamera;

fn view(factor: f32, orthographic: bool) -> ViewCamera {
    ViewCamera::from_scene(
        CanvasSceneCamera {
            position: if orthographic {
                [0., 0., 10.]
            } else {
                [3.5167928 * factor, 2.637594 * factor, 4.6890564 * factor]
            },
            rotation_degrees: [-24.227741, 36.869904, 0.],
            target: Some([0.; 3]),
            up: Some([0., 1., 0.]),
            projection: if orthographic {
                CanvasProjection::Orthographic {
                    vertical_size: 8.,
                    near: 0.05,
                    far: 5000.,
                }
            } else {
                CanvasProjection::Perspective {
                    vertical_fov_degrees: 45.,
                    near: 0.05,
                    far: 5000.,
                }
            },
            cull_mask: CanvasLayerMask::ALL,
        },
        [1048, 756],
    )
    .unwrap()
}
fn object() -> CanvasSceneObject {
    let mut o = CanvasSceneObject::new("owner", CanvasSceneShape::Cube);
    o.mesh_asset = Some("original-r6-plane-triangles".into());
    o.pick_triangles = vec![
        [[-2., 1., 0.], [-2., -1., 0.], [2., -1., 0.]],
        [[2., -1., 0.], [2., 1., 0.], [-2., 1., 0.]],
    ]
    .into();
    o
}
fn query(
    camera: ViewCamera,
    scene: &CanvasSceneSnapshot,
    sample: CanvasSurfaceSample,
) -> (CanvasInputOutcome, bool) {
    let p = camera.project_surface_sample(sample).unwrap();
    front_surface_target_with_sample(camera, scene, [p[0], p[1]], 1048. / 756., Some(sample))
}
#[test]
fn surface_sample_r6_vertex_and_edge_keep_one_scan_at_four_zooms_and_orthographic() {
    let scene = CanvasSceneSnapshot {
        objects: vec![object()],
        ..Default::default()
    };
    let vertices = [[-2., -1., 0.], [2., -1., 0.], [2., 1., 0.], [-2., 1., 0.]];
    let mut old_false_rejects = 0;
    for orthographic in [false, true] {
        for factor in [1., 0.5, 2., 8.] {
            let camera = view(factor, orthographic);
            let samples = vertices
                .into_iter()
                .map(CanvasSurfaceSample::Point)
                .chain((0..4).map(|i| CanvasSurfaceSample::Segment {
                    endpoints: [vertices[i], vertices[(i + 1) % 4]],
                    screen_fraction: 0.5,
                }));
            for sample in samples {
                let p = camera.project_surface_sample(sample).unwrap();
                work::reset();
                let (front, contact) = query(camera, &scene, sample);
                assert_eq!(work::snapshot().triangles, 2, "同一次Surface查询不得重扫");
                if let Some(owner) = front.picked_object_id.as_deref() {
                    assert_eq!(owner, "owner");
                    assert!(contact, "实际显示顶点/边必须取得同位证书: {sample:?}");
                    let near = camera
                        .project_world_depth(front.picked_world_position.unwrap())
                        .unwrap();
                    old_false_rejects += usize::from(p[2] < near[2]);
                }
            }
        }
    }
    assert!(old_false_rejects > 0, "必须保留原R6严格深度误拒的真实触发");
}
#[test]
fn surface_sample_does_not_certify_same_owner_front_triangle_readonly_or_builtin() {
    let camera = view(1., false);
    let sample = CanvasSurfaceSample::Point([-2., -1., 0.]);
    let mut front = object();
    front.pick_triangles = vec![[[-4., -4., 2.], [4., -4., 2.], [0., 4., 2.]]].into();
    // 同owner里另一个实际前景三角；后面的端点不能借“该owner确有端点”穿透。
    let mut same = object();
    same.pick_triangles = front
        .pick_triangles
        .iter()
        .copied()
        .chain(same.pick_triangles.iter().copied())
        .collect::<Vec<_>>()
        .into();
    let scene = CanvasSceneSnapshot {
        objects: vec![same],
        ..Default::default()
    };
    let (out, contact) = query(camera, &scene, sample);
    assert_eq!(out.picked_object_id.as_deref(), Some("owner"));
    assert!(!contact);
    front.id = "different-owner".into();
    let mut scene = CanvasSceneSnapshot {
        objects: vec![object(), front],
        ..Default::default()
    };
    let (out, contact) = query(camera, &scene, sample);
    assert_eq!(out.picked_object_id.as_deref(), Some("different-owner"));
    assert!(!contact);
    scene.objects.remove(1);
    scene.objects[0].selectable = false;
    let (out, contact) = query(camera, &scene, sample);
    assert!(out.pointer_surface_blocked_reason.is_some());
    assert!(!contact);
    let mut cube = CanvasSceneObject::new("builtin", CanvasSceneShape::Cube);
    cube.position = [0., 0., 2.];
    cube.scale = [4., 4., 0.5];
    scene.objects = vec![object(), cube];
    let (out, contact) = query(camera, &scene, sample);
    assert_eq!(out.picked_object_id.as_deref(), Some("builtin"));
    assert!(!contact);
    // 旧Codec容差可能允许源点与显示点有微差；本有限证书不得将它们当相同输入。
    scene.objects = vec![object()];
    assert!(
        !query(
            camera,
            &scene,
            CanvasSurfaceSample::Point([-2., -1., -f32::EPSILON])
        )
        .1
    );
    assert!(!query(camera, &scene, CanvasSurfaceSample::Point([0.; 3])).1);
}
#[test]
fn surface_sample_keeps_role_mask_hidden_and_mirrored_nonuniform_transform() {
    use crate::canvas_scene::CanvasInteractionRole;
    let camera = view(1., false);
    let sample = CanvasSurfaceSample::Point([-2., -1., 0.]);
    for role in [
        CanvasInteractionRole::SelectionProxy,
        CanvasInteractionRole::VisualFeedback,
    ] {
        let mut front = object();
        front.id = "feedback".into();
        front.position[2] = 2.;
        front.interaction_role = role;
        let scene = CanvasSceneSnapshot {
            objects: vec![object(), front],
            ..Default::default()
        };
        let (out, contact) = query(camera, &scene, sample);
        assert_eq!(out.picked_object_id.as_deref(), Some("owner"));
        assert!(contact);
    }
    for masked in [false, true] {
        let mut front = object();
        front.position[2] = 2.;
        front.id = "excluded".into();
        if masked {
            front.layers = CanvasLayerMask::NONE;
        } else {
            front.visible = false;
        }
        let scene = CanvasSceneSnapshot {
            objects: vec![object(), front],
            ..Default::default()
        };
        let (out, contact) = query(camera, &scene, sample);
        assert_eq!(out.picked_object_id.as_deref(), Some("owner"));
        assert!(contact);
    }
    let mut o = object();
    o.position = [1., 2., -3.];
    o.rotation_degrees = [15., -20., 30.];
    o.scale = [-2., 0.75, 1.5];
    let matrix = object_transform(&o);
    let [a, b, _] = o.pick_triangles[0].map(|p| {
        let p = matrix * Vec4::new(p[0], p[1], p[2], 1.);
        [p.x, p.y, p.z]
    });
    assert!(surface_sample::triangle_contacts_sample(
        &o,
        o.pick_triangles[0],
        CanvasSurfaceSample::Point(a)
    ));
    assert!(surface_sample::triangle_contacts_sample(
        &o,
        o.pick_triangles[0],
        CanvasSurfaceSample::Segment {
            endpoints: [b, a],
            screen_fraction: 0.25
        }
    ));
    assert!(!surface_sample::triangle_contacts_sample(
        &o,
        o.pick_triangles[0],
        CanvasSurfaceSample::Point([-2., -1., 0.])
    ));
    assert!(camera
        .project_surface_sample(CanvasSurfaceSample::Segment {
            endpoints: [a, b],
            screen_fraction: f64::NAN
        })
        .is_none());
}
