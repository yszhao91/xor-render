//! 逐actual Buffer回读完整字节；容量与实际owner票据对应，不能仅观察CPU目录。
use super::*;
use crate::canvas_wgpu::scene::mesh::GeometryDrawAddress;

pub(in crate::canvas_wgpu::scene::gpu_tests) fn words(
    context: &Arc<GpuContext>,
    buffer: &wgpu::Buffer,
    label: &str,
) -> Vec<u32> {
    let device = context.device();
    assert!(buffer.size() <= device.limits().max_buffer_size);
    let target = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("实际分页资源独立回读"),
        size: buffer.size(),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_buffer_to_buffer(buffer, 0, &target, 0, buffer.size());
    let (tx, rx) = std::sync::mpsc::channel();
    encoder.map_buffer_on_submit(&target, wgpu::MapMode::Read, .., move |result| {
        tx.send(result).unwrap();
    });
    context.queue().submit([encoder.finish()]);
    super::super::target_budget::support::wait(device);
    rx.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
    let mapped = target.slice(..).get_mapped_range();
    super::super::image::save(label, "u32", &mapped);
    let result = mapped
        .as_chunks::<4>()
        .0
        .iter()
        .map(|word| u32::from_le_bytes(*word))
        .collect();
    drop(mapped);
    target.unmap();
    result
}

fn address(value: &GeometryDrawAddress) -> serde_json::Value {
    serde_json::json!({"page":value.page.0,
        "triangles":[value.triangles.start,value.triangles.end],
        "edges":[value.edges.start,value.edges.end]})
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn save(
    label: &str,
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
) -> u64 {
    let scene = &renderer.scene;
    let mesh = &scene.mesh;
    // 观察期间持有每实际Buffer及其配对lease，直到下面所有真实提交/回读完成。
    let actual = scene.geometry_pages.test_pages();
    let page_limit = scene
        .config
        .geometry_page_bytes
        .min(context.device().limits().max_buffer_size);
    let mut sum = [0_u64; 2];
    let mut used = [0_u64; 2];
    let mut pages = Vec::new();
    for (slot, page) in actual.iter().enumerate() {
        let cpu = mesh.geometry_pages.get(slot);
        let payloads: [&[u8]; 2] = cpu.map_or([&[], &[]], |cpu| {
            [
                bytemuck::cast_slice(&cpu.vertices),
                bytemuck::cast_slice(&cpu.indices),
            ]
        });
        let mut resources = Vec::new();
        for (index, role) in ["vertices", "indices"].into_iter().enumerate() {
            let (buffer, lease) = &page[index];
            assert_eq!(buffer.size(), lease.bytes());
            assert!(buffer.size() <= page_limit);
            let raw_label = format!("{label}-page-{slot}-{role}");
            let raw = words(context, buffer, &raw_label);
            let bytes: Vec<_> = raw.iter().flat_map(|word| word.to_le_bytes()).collect();
            assert_eq!(
                &bytes[..payloads[index].len()],
                payloads[index],
                "实际页{slot} {role}来源字节"
            );
            sum[index] += buffer.size();
            used[index] += payloads[index].len() as u64;
            resources.push(
                serde_json::json!({"role":role,"buffer":format!("{buffer:?}"),
                "capacity_bytes":buffer.size(),"lease_bytes":lease.bytes(),"lease_id":lease.id(),
                "used_bytes":payloads[index].len(),"usage":format!("{:?}",buffer.usage()),
                "raw_label":raw_label,"cpu_payload_equal":true}),
            );
        }
        let extent = mesh
            .page_extents
            .get(slot)
            .map(|extent| [extent.vertices, extent.indices]);
        pages.push(serde_json::json!({"slot":slot,"extent":extent,"resources":resources}));
    }
    let memory = scene.geometry_pages.memory();
    assert_eq!(
        [memory.vertex_capacity_bytes, memory.index_capacity_bytes],
        sum
    );
    assert_eq!([memory.vertex_used_bytes, memory.index_used_bytes], used);
    assert_eq!(memory.current_capacity_bytes, sum[0] + sum[1]);
    assert_eq!(memory.page_count as usize, actual.len());
    assert!(memory.current_capacity_bytes <= memory.live_capacity_bytes);
    let capacity = scene.geometry_pages.capacities();
    let graph = scene.graph.geometry_layout();
    assert_eq!(capacity, &graph[..], "图必须导入当前实际descriptor目录");
    let layout: Vec<_> = capacity
        .iter()
        .map(|page| [page.vertices, page.indices])
        .collect();
    let base: Vec<_> = mesh
        .base_bins
        .iter()
        .map(|bin| {
            serde_json::json!({
                "base_batch":bin.base_batch,"geometry":address(&bin.geometry),
                "sources":[mesh.batches[bin.base_batch as usize].instances.start,
                    mesh.batches[bin.base_batch as usize].instances.end],
            })
        })
        .collect();
    let fragments: Vec<_> = mesh
        .base_fragments
        .iter()
        .map(|span| [span.start, span.end])
        .collect();
    let lod: Vec<_> = mesh.lod.bins.iter().map(|bin| serde_json::json!({
        "base_batch":bin.base_batch,"level":bin.level,"sources":[bin.sources.start,bin.sources.end],
        "geometry":address(&bin.geometry),
    })).collect();
    let limits = context.device().limits();
    let document = serde_json::json!({"status":"ACTUAL_PAGES_READBACK_PASS",
        "adapter":format!("{:?}",context.adapter().get_info()),
        "device_limits":{"max_buffer_size":limits.max_buffer_size,
            "max_storage_buffer_binding_size":limits.max_storage_buffer_binding_size,
            "max_storage_buffers_per_shader_stage":limits.max_storage_buffers_per_shader_stage},
        "page_policy_bytes":scene.config.geometry_page_bytes,"effective_page_limit":page_limit,
        "memory":memory,"pages":pages,"layout":layout,"graph_layout":layout,
        "source_objects":mesh.instance_objects,"base_bins":base,"base_fragments":fragments,
        "lod_bins":lod,"logical_vertex_bytes":std::mem::size_of_val(mesh.vertices.as_slice()),
        "logical_index_bytes":std::mem::size_of_val(mesh.indices.as_slice()),
        "diagnostics":renderer.diagnostics(),"new_performance":"UNMEASURED"});
    super::super::image::save(
        label,
        "json",
        &serde_json::to_vec_pretty(&document).unwrap(),
    );
    memory.current_capacity_bytes
}
