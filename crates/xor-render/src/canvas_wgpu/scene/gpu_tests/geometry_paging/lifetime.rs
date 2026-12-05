//! 整帧纯读旧页、全批早拒绝/退款及取消恢复；不同于资源页局部COW单位合同。
use super::*;
use crate::canvas_wgpu::{
    resource_budget::{AllocationIdentity, ResourceLease},
    CanvasRenderError,
};

#[test]
#[ignore = "真实GPU：分页整帧old command、全活峰值早拒绝/退款重试、全取消权威恢复及fresh Color/HDR"]
fn paged_frame_old_command_peak_rejection_refund_retry_and_cancelled_recovery() {
    let context = fixture::context(128 << 10);
    let (scene, assets) = data::version(1);
    let mut probe = fixture::renderer(&context, &scene, &assets, config(1 << 20));
    fixture::draw(&mut probe, &context);
    fixture::settle(&mut probe, &context);
    let bytes = observation::save("e48-paging-lifetime-capacity-probe", &probe, &context);
    assert!(probe.scene.geometry_pages.capacities().len() > 1);
    drop(probe);
    let limit = 2 * bytes + 8;
    let mut renderer = fixture::renderer(&context, &scene, &assets, config(limit));
    let first = fixture::draw(&mut renderer, &context);
    fixture::settle(&mut renderer, &context);
    assert_eq!(capacity(&renderer), bytes);
    let held = fixture::encode(&mut renderer, &context).unwrap();
    assert_eq!(renderer.diagnostics().uploaded_vertex_bytes, 0);
    assert_eq!(renderer.diagnostics().uploaded_index_bytes, 0);
    let old_owners = owners(&renderer);
    let old_ids = ids(&renderer);
    let old_command = held.encoder.finish();
    let (_, assets_b) = data::version(2);
    renderer.set_assets(&assets_b);
    let second = fixture::draw(&mut renderer, &context);
    fixture::equal(
        "e48-paging-lifetime-version-b",
        &second,
        &fresh(&context, 2),
    );
    fixture::settle(&mut renderer, &context);
    let budget = renderer.scene.geometry_pages.budget().clone();
    assert_eq!(capacity(&renderer), bytes);
    assert_ne!(ids(&renderer), old_ids, "资产修改确实创建新物理页owner");
    assert_eq!(
        budget.used_bytes(),
        2 * bytes,
        "old command纯读的全部A页仍收费"
    );
    observation::save("e48-paging-lifetime-version-b", &renderer, &context);
    let (_, assets_c) = data::version(3);
    renderer.set_assets(&assets_c);
    let current = owners(&renderer);
    let current_ids = ids(&renderer);
    let dirty = (
        renderer.assets_dirty,
        renderer.scene_dirty,
        renderer.lighting_dirty,
    );
    let revision = renderer.scene.asset_meshes["versioned"].revision;
    let diagnostics = renderer.diagnostics().clone();
    let pending = renderer.upload_pool.test_pending_transfer_count();
    let error = match fixture::encode(&mut renderer, &context) {
        Err(error) => error,
        Ok(_) => panic!("第三代峰值必须在GPU创建/业务提交之前拒绝"),
    };
    super::super::image::save("e48-paging-lifetime-rejected", "json", &serde_json::to_vec_pretty(&serde_json::json!({
        "error":format!("{error:?}"),"limit":limit,"current":bytes,"live_before":2*bytes,
        "old_owner_ids":format!("{old_ids:?}"),"current_owner_ids":format!("{current_ids:?}"),
        "pending_transfer_count":pending,"diagnostics":diagnostics,
        "atomic_contract":"all new physical pages admitted before asset/mesh/owner/dirty/replay mutation",
    })).unwrap());
    assert!(
        matches!(error, CanvasRenderError::GpuResourceBudgetExceeded {
        resource: "场景共享几何Buffer", requested_bytes, reserved_bytes, max_bytes,
    } if requested_bytes == bytes && reserved_bytes == 2 * bytes && max_bytes == limit)
    );
    assert!(same(&renderer, &current));
    assert_eq!(ids(&renderer), current_ids);
    assert_eq!(
        (
            renderer.assets_dirty,
            renderer.scene_dirty,
            renderer.lighting_dirty
        ),
        dirty
    );
    assert_eq!(renderer.scene.asset_meshes["versioned"].revision, revision);
    assert_eq!(renderer.diagnostics(), &diagnostics);
    assert_eq!(renderer.upload_pool.test_pending_transfer_count(), pending);
    assert_eq!(budget.used_bytes(), 2 * bytes, "失败计划的所有预留必须退款");
    drop(current);
    // 提交真实旧命令，检查其A版本图像；B已提交不能把A几何改写为新页。
    context.queue().submit([old_command]);
    let old_capture = capture(&context, held.output, held.hdr);
    fixture::equal("e48-paging-lifetime-old-command-a", &old_capture, &first);
    fixture::settle(&mut renderer, &context);
    assert_eq!(
        budget.used_bytes(),
        2 * bytes,
        "观察者也持同allocation票据，不能提前退款"
    );
    drop(old_owners);
    assert_eq!(budget.used_bytes(), bytes);
    let cancelled = fixture::encode(&mut renderer, &context).unwrap();
    assert_eq!(
        renderer.scene.asset_meshes["versioned"].revision, 3,
        "退款后同一C输入获准，尚未提交"
    );
    // 比较非拥有allocation身份时，同版实际Buffer和票据必须一直由观察容器持有。
    let cancelled_owners = owners(&renderer);
    let cancelled_ids = ids(&renderer);
    drop(cancelled);
    let frame = renderer.upload_pool.begin(context.device()).unwrap();
    assert!(frame.scene_rebuild_required);
    drop(frame);
    assert_eq!(budget.used_bytes(), bytes);
    let recovered = fixture::encode(&mut renderer, &context).unwrap();
    assert_ne!(
        ids(&renderer),
        cancelled_ids,
        "取消内容不能被新权威基线复用"
    );
    assert!(renderer.diagnostics().uploaded_vertex_bytes > 0);
    assert!(renderer.diagnostics().uploaded_index_bytes > 0);
    drop(cancelled_owners);
    let actual = recovered.submit(&context);
    fixture::equal(
        "e48-paging-lifetime-recovered-c",
        &actual,
        &fresh(&context, 3),
    );
    fixture::settle(&mut renderer, &context);
    observation::save("e48-paging-lifetime-recovered-c", &renderer, &context);
    assert_eq!(budget.used_bytes(), bytes);
    let final_owners = owners(&renderer);
    drop(renderer);
    assert_eq!(
        budget.used_bytes(),
        bytes,
        "实际观察Buffer和票据仍共同持最后owner"
    );
    drop(final_owners);
    assert_eq!(budget.used_bytes(), 0);
}

fn config(limit: u64) -> ProductionRendererConfig {
    ProductionRendererConfig {
        geometry_budget_bytes: limit,
        gpu_visibility: false,
        gpu_multi_draw: false,
        ..fixture::config(4096, false, false)
    }
}

fn fresh(ctx: &Arc<GpuContext>, revision: u64) -> fixture::Capture {
    let (scene, assets) = data::version(revision);
    fixture::draw(
        &mut fixture::renderer(ctx, &scene, &assets, config(1 << 20)),
        ctx,
    )
}

fn capture(
    ctx: &Arc<GpuContext>,
    output: wgpu::Texture,
    hdr: Option<wgpu::Texture>,
) -> fixture::Capture {
    fixture::Capture {
        output: super::super::target_budget::support::read(&output, 4, ctx.device(), ctx.queue()),
        hdr: super::super::target_budget::support::read(
            &hdr.unwrap(),
            8,
            ctx.device(),
            ctx.queue(),
        ),
    }
}

fn owners(renderer: &WgpuCanvasRenderer) -> Vec<[(wgpu::Buffer, ResourceLease); 2]> {
    renderer.scene.geometry_pages.test_pages()
}

fn ids(renderer: &WgpuCanvasRenderer) -> Vec<AllocationIdentity> {
    owners(renderer)
        .iter()
        .flatten()
        .map(|(_, lease)| lease.allocation_identity())
        .collect()
}

fn capacity(renderer: &WgpuCanvasRenderer) -> u64 {
    owners(renderer)
        .iter()
        .flatten()
        .map(|(buffer, lease)| {
            assert_eq!(buffer.size(), lease.bytes());
            buffer.size()
        })
        .sum()
}

fn same(renderer: &WgpuCanvasRenderer, expected: &[[(wgpu::Buffer, ResourceLease); 2]]) -> bool {
    let current = owners(renderer);
    current.len() == expected.len()
        && current
            .iter()
            .flatten()
            .zip(expected.iter().flatten())
            .all(|((a, la), (b, lb))| a == b && la.same_allocation(lb))
}
