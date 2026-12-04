//! 旧A只读版本与B复制重放在NoRender/RendererDrop后有不同最后拥有者。
use super::*;

#[test]
#[ignore = "真实GPU：old group2纯读不随NoRender继承，new panorama/params Copy必须保留"]
fn no_render_inherits_real_copy_targets_without_old_environment_reads() {
    let (device, queue) = device(false);
    let a = fixtures::analytic(8, fixtures::Field::Constant([0.25, 2.0, 10.0]), 1);
    let (a_scene, a_assets) = fixtures::scene(&a);
    let mut renderer = support::renderer(&device, &a_scene, &a_assets, support::config());
    support::frame::encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    state::settle(&mut renderer, &device, &queue);
    let a_outputs = renderer.scene.environment.test_outputs().unwrap();
    assert!(a_outputs.panorama.is_none() && a_outputs.source_cube.is_none());
    assert!(a_outputs.projection_radiance.is_none() && a_outputs.projection_directions.is_none());
    let old_bytes = a_outputs.diffuse.lease.bytes()
        + a_outputs.prefilter.lease.bytes()
        + a_outputs.params.lease.bytes();
    let account = renderer.scene.environment.test_budget();
    let old_reader = support::frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    assert_eq!(renderer.diagnostics().environment.source_uploaded_bytes, 0);
    assert!(!renderer.diagnostics().environment.cook_required);
    let b = fixtures::analytic(8, fixtures::Field::Constant([10.0, 0.25, 2.0]), 2);
    let (b_scene, b_assets) = fixtures::scene(&b);
    renderer.set_assets(&b_assets);
    renderer.set_scene(&b_scene);
    let pending = support::frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    let b_outputs = renderer.scene.environment.test_outputs().unwrap();
    assert_eq!(
        a_outputs.dfg.texture, b_outputs.dfg.texture,
        "同epoch/BRDF已Ready DFG才能复用"
    );
    assert!(a_outputs.dfg.lease.same_allocation(&b_outputs.dfg.lease));
    assert_ne!(a_outputs.diffuse.texture, b_outputs.diffuse.texture);
    let copied_bytes =
        b_outputs.panorama.as_ref().unwrap().lease.bytes() + b_outputs.params.lease.bytes();
    // B真实命令仍未提交，后续空帧必须重放它；先submit会使begin正确退役Copy前缀。
    // B/fresh图像另由deferred_source_encoders专项验证，这里只检验实际Copy拥有者。
    drop(a_outputs);
    drop(b_outputs);
    let empty = state::no_render(&mut renderer, &device, &queue);
    assert_eq!(renderer.upload_pool.test_last_read_resource_count(), 0);
    assert!(!renderer.diagnostics().environment.cook_required);
    assert_eq!(renderer.diagnostics().environment.bindings_created, 0);
    assert!(renderer.diagnostics().replayed_upload_bytes > 0);
    assert!(renderer.diagnostics().replayed_upload_copy_commands > 0);
    let before = account.used_bytes();
    drop(old_reader);
    drop(pending);
    drop(renderer.upload_pool.begin(&device).unwrap());
    assert_eq!(
        before - account.used_bytes(),
        old_bytes,
        "只退真实A旧diffuse/prefilter/params，不能继承A纯读"
    );
    drop(renderer);
    assert_eq!(
        account.used_bytes(),
        copied_bytes,
        "未提交NoRender仍保留B真实panorama/params复制目标"
    );
    drop(empty);
    assert_eq!(account.used_bytes(), 0, "最后实际copy命令Drop才能退款");
}
