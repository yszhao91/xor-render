//! Immediate同址参数Copy与Bounded参数COW分别验收；空帧直接走生产入口。
use super::*;
use crate::production::EnvironmentUpdatePolicy;

pub(super) fn verify() {
    let (device, queue) = device(false);
    let asset = fixtures::analytic(1024, fixtures::Field::Direction, 1);
    for policy in [
        EnvironmentUpdatePolicy::Immediate,
        EnvironmentUpdatePolicy::Bounded,
    ] {
        for reuse in [false, true] {
            case(&device, &queue, &asset, policy, reuse);
        }
    }
}

fn case(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    asset: &crate::production::RenderEnvironmentAsset,
    policy: EnvironmentUpdatePolicy,
    reuse: bool,
) {
    let label = format!("e42-{policy:?}-{reuse}");
    let (mut scene, assets) = fixtures::scene(asset);
    let mut config = super::super::support::config();
    config.environment_update_policy = policy;
    let mut renderer = super::super::support::renderer(device, &scene, &assets, config);
    renderer
        .scene
        .environment
        .test_force_cook_binding_reuse(reuse)
        .unwrap();
    let seed = ready(&mut renderer, device, queue, asset, &label);
    super::super::state::settle(&mut renderer, device, queue);
    let old = renderer.scene.environment.test_outputs().unwrap();
    let budget = renderer.scene.environment.test_budget();
    let before_bytes = budget.used_bytes();
    scene.environment.intensity = 1.25;
    renderer.set_environment(&scene.environment).unwrap();
    let pending =
        super::super::support::frame::encode(&mut renderer, device, queue, [64, 64]).unwrap();
    let diagnostics = renderer.diagnostics().environment.clone();
    let current = renderer.scene.environment.test_outputs().unwrap();
    let scalar = pending.submit(device, queue);
    super::super::support::save_frame(&format!("{label}-scalar"), &scalar);
    assert_ne!(seed, scalar, "参数更新必须影响真实HDR/Color");
    assert_eq!(old.diffuse.texture, current.diffuse.texture);
    assert_eq!(old.prefilter.texture, current.prefilter.texture);
    assert_eq!(old.dfg.texture, current.dfg.texture);
    let cow = policy == EnvironmentUpdatePolicy::Bounded;
    assert_eq!(old.params.buffer != current.params.buffer, cow);
    assert_eq!(
        !old.params.lease.same_allocation(&current.params.lease),
        cow
    );
    assert!(!diagnostics.cook_required);
    // 这里统计FS的group2：Bounded更换params时必须重建一次，不能误当成Cook BG。
    assert_eq!(
        (diagnostics.recipe_count, diagnostics.bindings_created),
        (0, u32::from(cow))
    );
    if cow {
        assert_eq!(
            diagnostics.update.as_ref().unwrap().parameters_new_bytes,
            64
        );
    } else {
        assert_eq!(diagnostics.params_uploaded_bytes, 64);
    }
    super::super::state::settle(&mut renderer, device, queue);
    let settled_bytes = budget.used_bytes();
    assert_eq!(settled_bytes, before_bytes + u64::from(cow) * 64);
    let no_render = super::super::state::no_render(&mut renderer, device, queue);
    let empty = renderer.diagnostics().environment.clone();
    no_render.submit(device, queue);
    let after_empty = budget.used_bytes();
    assert_eq!(after_empty, settled_bytes);
    assert!(!empty.cook_required);
    assert_eq!(
        (
            empty.source_uploaded_bytes,
            empty.params_uploaded_bytes,
            empty.recipe_count,
            empty.bindings_created
        ),
        (0, 0, 0, 0)
    );
    let pending =
        super::super::support::frame::encode(&mut renderer, device, queue, [64, 64]).unwrap();
    let stable = renderer.diagnostics().environment.clone();
    let stable_image = pending.submit(device, queue);
    super::super::support::save_frame(&format!("{label}-stable"), &stable_image);
    assert_eq!(stable_image, scalar);
    assert_eq!(
        (
            stable.source_uploaded_bytes,
            stable.params_uploaded_bytes,
            stable.recipe_count,
            stable.bindings_created
        ),
        (0, 0, 0, 0)
    );
    assert!(renderer
        .scene
        .environment
        .test_cook_binding_snapshot()
        .is_none());
    let modes = renderer.scene.environment.test_cook_binding_modes();
    assert_eq!(modes, (reuse, Some(reuse), None));
    assert!(renderer
        .scene
        .environment
        .test_force_cook_binding_reuse(!reuse)
        .is_err());
    assert_eq!(renderer.scene.environment.test_cook_binding_modes(), modes);
    let fresh = super::super::state::fresh(
        device,
        queue,
        &scene,
        &assets,
        super::super::support::config(),
    );
    super::super::support::save_frame(&format!("{label}-fresh"), &fresh);
    assert_eq!(scalar, fresh);
    super::super::state::settle(&mut renderer, device, queue);
    let retained = budget.used_bytes();
    drop(old);
    let refunded = budget.used_bytes();
    assert_eq!(refunded, retained - u64::from(cow) * 64);
    super::super::support::save_report(
        &format!("{label}-scalar-contract"),
        serde_json::json!({
            "policy":format!("{policy:?}"),"reuse":reuse,"cow":cow,
            "scalar":diagnostics,"no_render":empty,"stable":stable,"modes":modes,
            "before_bytes":before_bytes,"settled_bytes":settled_bytes,
            "after_empty_bytes":after_empty,"before_old_drop_bytes":retained,"after_old_drop_bytes":refunded,
            "fresh_color_hdr_byte_exact":true,
        }),
    );
}

fn ready(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    asset: &crate::production::RenderEnvironmentAsset,
    label: &str,
) -> super::super::support::frame::Capture {
    for index in 0..512 {
        let pending =
            super::super::support::frame::encode(renderer, device, queue, [64, 64]).unwrap();
        let diagnostics = renderer.diagnostics().environment.clone();
        let image = pending.submit(device, queue);
        super::super::support::save_frame(&format!("{label}-ready-{index}"), &image);
        super::super::support::save_report(
            &format!("{label}-ready-{index}"),
            serde_json::json!({"environment":diagnostics}),
        );
        let active = diagnostics.update.as_ref().is_none_or(|update| {
            update.candidate.is_none()
                && update.active.as_ref().is_some_and(|id| {
                    id.revision == asset.revision() && id.content_id == asset.content_id()
                })
        });
        if diagnostics.ready && active {
            return image;
        }
    }
    panic!("原512真实提交边界内未Ready");
}
