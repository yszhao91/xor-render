//! 每次图像经过公开Canvas入口；只增长实际重复几何，不替换内部附件/读取资源。
pub(super) use super::super::target_budget::support::{compare, encode, encode_requests, wait};
use super::*;

pub(super) fn fixture(copies: usize) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (scene, mut assets) = super::super::hdr_numerics::fixture();
    let mesh = &mut assets.meshes[0];
    let source_vertices = mesh.vertices.clone();
    let source_indices = mesh.indices.clone();
    mesh.revision = copies as u64;
    mesh.vertices = (0..copies)
        .flat_map(|_| source_vertices.iter().copied())
        .collect::<Vec<_>>()
        .into();
    mesh.indices = (0..copies)
        .flat_map(|copy| {
            let offset = (copy * source_vertices.len()) as u32;
            source_indices.iter().map(move |index| *index + offset)
        })
        .collect::<Vec<_>>()
        .into();
    assert_eq!(mesh.submeshes.len(), 1);
    mesh.submeshes[0].index_count = mesh.indices.len() as u32;
    mesh.submeshes[0].edge_indices = Some(Vec::new().into());
    mesh.validate().unwrap();
    (scene, assets)
}

pub(super) fn renderer(device: &wgpu::Device, copies: usize, limit: u64) -> WgpuCanvasRenderer {
    let mut config = super::super::texture_uploads::config();
    config.geometry_budget_bytes = limit;
    config.max_pending_upload_frames = 16;
    let mut renderer = WgpuCanvasRenderer::with_config(device, FORMAT, 1, config);
    let (scene, assets) = fixture(copies);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_scene(&scene);
    renderer.set_assets(&assets);
    renderer
}

pub(super) fn capacities(device: &wgpu::Device, copies: usize) -> u64 {
    let probe = renderer(device, copies, 1 << 30);
    let assets = probe
        .scene
        .plan_asset_upload(
            &probe.asset_snapshot,
            device,
            device.limits().max_buffer_size.min(16 << 20),
        )
        .unwrap();
    let plan = probe
        .scene
        .plan_asset_scene_resources(device, &probe.scene_snapshot, probe.gizmo_mode, &assets)
        .unwrap();
    let view = plan.capacity_view(&probe.scene);
    view.vertices + view.indices
}

pub(super) fn settle(renderer: &mut WgpuCanvasRenderer, device: &wgpu::Device) {
    drop(renderer.upload_pool.begin(device).unwrap());
}

pub(super) fn actual_capacity(renderer: &WgpuCanvasRenderer) -> u64 {
    let memory = renderer.scene.geometry_memory();
    let pages = renderer.scene.geometry_pages.test_pages();
    let vertices: u64 = pages.iter().map(|page| page[0].0.size()).sum();
    let indices: u64 = pages.iter().map(|page| page[1].0.size()).sum();
    assert_eq!(memory.vertex_capacity_bytes, vertices);
    assert_eq!(memory.index_capacity_bytes, indices);
    assert_eq!(memory.page_count as usize, pages.len());
    for page in &pages {
        for (buffer, lease) in page {
            assert_eq!(buffer.size(), lease.bytes());
        }
    }
    assert_eq!(
        memory.current_capacity_bytes,
        memory.vertex_capacity_bytes + memory.index_capacity_bytes
    );
    memory.current_capacity_bytes
}

pub(super) fn fresh(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    copies: usize,
) -> super::super::target_budget::support::Capture {
    encode(
        &mut renderer(device, copies, 1 << 30),
        device,
        queue,
        [64, 64],
    )
    .unwrap()
    .submit(device, queue)
}

// 测试观察者也持同一实际allocation的lease，不能只clone raw Buffer后提前退款。
pub(super) fn page_snapshot(
    renderer: &WgpuCanvasRenderer,
) -> Vec<(
    wgpu::Buffer,
    crate::canvas_wgpu::resource_budget::ResourceLease,
)> {
    renderer
        .scene
        .geometry_pages
        .test_pages()
        .into_iter()
        .flatten()
        .collect()
}

pub(super) fn lease_ids(
    renderer: &WgpuCanvasRenderer,
) -> Vec<crate::canvas_wgpu::resource_budget::AllocationIdentity> {
    renderer
        .scene
        .geometry_pages
        .test_leases()
        .iter()
        .flatten()
        .map(|lease| lease.allocation_identity())
        .collect()
}

pub(super) fn same_geometry(
    renderer: &WgpuCanvasRenderer,
    expected: &[(
        wgpu::Buffer,
        crate::canvas_wgpu::resource_budget::ResourceLease,
    )],
) -> bool {
    let actual = page_snapshot(renderer);
    actual.len() == expected.len()
        && actual
            .iter()
            .zip(expected)
            .all(|((a, la), (b, lb))| a == b && la.same_allocation(lb))
}
