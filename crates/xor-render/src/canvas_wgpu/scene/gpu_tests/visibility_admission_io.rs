//! 预算回归每帧使用独立输出附件。
use super::FORMAT;

/// 实际拒绝后核对旧host收费与Copy日志；begin仅观察，不创建新暂存。
pub(super) fn assert_pure_rejection_pool(
    renderer: &mut super::WgpuCanvasRenderer,
    device: &wgpu::Device,
    phase: &str,
    requested: u64,
    before_pending_transfers: usize,
) {
    let (reserved, capacity) = {
        let probe = renderer.upload_pool.begin(device).unwrap();
        (probe.reserved(), probe.capacity())
    };
    let pending_transfers = renderer.upload_pool.test_pending_transfer_count();
    super::image::save(
        &format!("visibility-admission-{phase}-pure-rejection"),
        "json",
        &serde_json::to_vec_pretty(&serde_json::json!({
            "requested_bytes":requested,"reserved_bytes":reserved,
            "new_frame_capacity":capacity,"max_bytes":super::UPLOAD_LIMIT,
            "before_pending_transfers":before_pending_transfers,
            "after_pending_transfers":pending_transfers,
            "stage":"first complete prepare, before scope/replay/business commit",
        }))
        .unwrap(),
    );
    assert_eq!(reserved, super::CHUNK, "拒绝不能增加占用或退费旧host");
    assert_eq!(capacity, 0, "未获准帧不能创建暂存块");
    assert_eq!(
        pending_transfers, before_pending_transfers,
        "首次纯拒绝不能增加或丢失旧在途Copy日志"
    );
}

pub(super) fn output(device: &wgpu::Device) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("visibility admission rejection isolated attachment"),
        size: wgpu::Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}
