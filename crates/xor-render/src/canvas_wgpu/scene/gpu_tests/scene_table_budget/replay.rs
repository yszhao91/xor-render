//! 稳定纯读帧不能被NoRender当作Copy依赖继承，空host不得长期持有场景六表。
use super::{support::*, *};

#[test]
#[ignore = "真实GPU：NoRender不继承对象四表/材质/bounds的纯Compute与Raster Read owner"]
fn stable_scene_table_readers_are_not_inherited_by_empty_host_replay() {
    let (device, queue) = device(false);
    let mut renderer = renderer(&device, 65, 1 << 20);
    encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    settle(&mut renderer, &device);
    let budget = budget(&renderer);
    let original = encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    assert_eq!(renderer.diagnostics().uploaded_instance_bytes, 0);
    assert_eq!(renderer.diagnostics().uploaded_material_parameter_bytes, 0);
    let empty = encode_requests(&mut renderer, &device, &queue, [64, 64], [64, 64], &[]).unwrap();
    let held_empty = empty.encoder.finish();
    drop(original);
    let last = encode_requests(&mut renderer, &device, &queue, [64, 64], [64, 64], &[]).unwrap();
    queue.submit([last.encoder.finish()]);
    wait(&device);
    settle(&mut renderer, &device);
    assert_eq!(renderer.upload_pool.test_pending_transfer_count(), 0);
    drop(renderer);
    assert_eq!(
        budget.used_bytes(),
        0,
        "空host不应继承实际compute/raster场景表读者"
    );
    drop(held_empty);
}
