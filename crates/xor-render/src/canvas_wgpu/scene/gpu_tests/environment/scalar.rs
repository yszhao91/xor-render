//! 环境标量只64B Copy；source/派生/DFG与真实合并group2稳定，参数按旧encoder重放。
use super::*;

#[test]
#[ignore = "真实GPU：强度/90度旋转只64B，0Cook/0新BG/0几何灯重装配并对照fresh"]
fn scalar_environment_changes_preserve_cooked_allocations_and_binding_identity() {
    let (device, queue) = device(false);
    let asset = fixtures::analytic(1024, fixtures::Field::Direction, 1);
    let (mut scene, assets) = fixtures::scene(&asset);
    let mut renderer = support::renderer(&device, &scene, &assets, support::config());
    let original = support::frame::encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    support::save_frame("e36-scalar-original", &original);
    state::settle(&mut renderer, &device, &queue);
    let outputs = renderer.scene.environment.test_outputs().unwrap();
    let (group, leases) = renderer.scene.test_lighting_binding_resources();
    for (case, input) in [
        crate::canvas_scene::CanvasSceneEnvironment {
            intensity: 2.0,
            ..scene.environment.clone()
        },
        crate::canvas_scene::CanvasSceneEnvironment {
            rotation_xyzw: [0.0, 0.5_f32.sqrt(), 0.0, 0.5_f32.sqrt()],
            ..scene.environment.clone()
        },
    ]
    .into_iter()
    .enumerate()
    {
        assert!(renderer.set_environment(&input).unwrap());
        scene.environment = input;
        let actual = support::frame::encode(&mut renderer, &device, &queue, [64, 64])
            .unwrap()
            .submit(&device, &queue);
        let expected = state::fresh(&device, &queue, &scene, &assets, support::config());
        let label = format!("e36-scalar-case{case}");
        support::save_frame(&label, &actual);
        support::save_frame(&format!("{label}-fresh"), &expected);
        assert_eq!(actual, expected);
        assert_ne!(actual, original);
        let diagnostics = renderer.diagnostics();
        assert_eq!(diagnostics.environment.source_uploaded_bytes, 0);
        assert_eq!(diagnostics.environment.params_uploaded_bytes, 64);
        assert!(!diagnostics.environment.cook_required);
        assert_eq!(diagnostics.environment.bindings_created, 0);
        assert_eq!(diagnostics.uploaded_vertex_bytes, 0);
        assert_eq!(diagnostics.uploaded_instance_bytes, 0);
        assert_eq!(diagnostics.local_lighting.uploaded_light_bytes, 0);
        let current = renderer.scene.environment.test_outputs().unwrap();
        for (a, b) in [
            (&outputs.diffuse, &current.diffuse),
            (&outputs.prefilter, &current.prefilter),
            (&outputs.dfg, &current.dfg),
        ] {
            assert_eq!(a.texture, b.texture);
            assert!(a.lease.same_allocation(&b.lease));
        }
        assert_eq!(outputs.params.buffer, current.params.buffer);
        assert!(outputs.params.lease.same_allocation(&current.params.lease));
        let (current_group, current_leases) = renderer.scene.test_lighting_binding_resources();
        assert_eq!(group, current_group);
        assert_eq!(leases.len(), current_leases.len());
        for (a, b) in leases.iter().zip(&current_leases) {
            assert!(a.same_allocation(b));
        }
    }
    state::settle(&mut renderer, &device, &queue);
    support::frame::encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    assert_eq!(renderer.diagnostics().environment.params_uploaded_bytes, 0);
    assert_eq!(renderer.diagnostics().environment.source_uploaded_bytes, 0);
    assert!(!renderer.diagnostics().environment.cook_required);
    assert_eq!(renderer.diagnostics().environment.bindings_created, 0);
}
