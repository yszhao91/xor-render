//! 当前能力缺口的真实全活版本准入；不重复旧LOD性能/图像全量回归。
mod support;
use super::{device, image};
use crate::canvas_wgpu::CanvasRenderError;
use support::*;

#[test]
#[ignore = "真实GPU：LOD全部11 descriptor/旧未提交Read峰值/拒绝原子与退款后实际生产重试"]
fn mesh_lod_budget_keeps_old_command_versions_and_rejects_before_commit() {
    let (device, queue) = device(false);
    let [a, b, c] = [1, 65, 257].map(|count| capacity(&device, &queue, count));
    assert!(a < b && b < c);
    let limit = b + c;
    let mut renderer = renderer(&device, 1, limit);
    encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    settle(&mut renderer, &device);
    let held = encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    let held_command = held.encoder.finish();
    renderer.set_scene(&fixture(65));
    encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    settle(&mut renderer, &device);
    let before = memory(&renderer);
    assert_eq!(
        (before.current_capacity_bytes, before.live_capacity_bytes),
        (b, a + b)
    );
    let handles = renderer
        .scene
        .lod
        .as_ref()
        .unwrap()
        .test_outputs()
        .map(Clone::clone);
    let mesh = renderer.scene.mesh.instances.clone();
    renderer.set_scene(&fixture(257));
    let dirty = (
        renderer.scene_dirty,
        renderer.assets_dirty,
        renderer.lighting_dirty,
    );
    let diagnostic = renderer.diagnostics().clone();
    let pending = renderer.upload_pool.test_pending_transfer_count();
    let error = encode(&mut renderer, &device, &queue, [64, 64])
        .err()
        .expect("旧目录尚活着必须拒绝峰值");
    image::save(
        "mesh-lod-budget-live-peak",
        "json",
        &serde_json::to_vec_pretty(&serde_json::json!({
            "capacities": [a,b,c], "before": before, "after": memory(&renderer),
            "error": format!("{error:?}"), "limit":limit
        }))
        .unwrap(),
    );
    assert!(
        matches!(error, CanvasRenderError::GpuResourceBudgetExceeded {
        resource: "GPU Mesh LOD全部存活Buffer", requested_bytes, reserved_bytes, max_bytes,
    } if requested_bytes == c && reserved_bytes == a + b && max_bytes == limit)
    );
    assert_eq!(memory(&renderer), before);
    assert_eq!(renderer.scene.mesh.instances, mesh);
    assert_eq!(
        renderer
            .scene
            .lod
            .as_ref()
            .unwrap()
            .test_outputs()
            .map(Clone::clone),
        handles
    );
    assert_eq!(
        (
            renderer.scene_dirty,
            renderer.assets_dirty,
            renderer.lighting_dirty
        ),
        dirty
    );
    assert_eq!(renderer.diagnostics(), &diagnostic);
    assert_eq!(renderer.upload_pool.test_pending_transfer_count(), pending);
    drop(handles);
    drop(held_command);
    drop((held.output, held.hdr));
    assert_eq!(memory(&renderer).live_capacity_bytes, b);
    let actual = encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    settle(&mut renderer, &device);
    assert_eq!(memory(&renderer).live_capacity_bytes, c);
    let mut fresh = renderer_for_reference(&device);
    let expected = encode(&mut fresh, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    super::target_budget::support::compare("mesh-lod-budget-after-release", &actual, &expected);
}

fn renderer_for_reference(device: &wgpu::Device) -> super::super::super::WgpuCanvasRenderer {
    support::renderer(device, 257, 1 << 30)
}
