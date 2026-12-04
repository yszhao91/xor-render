//! 独立顺序过滤原Args五word；不调用旧cap3 oracle或复制prefix算法。
use super::*;
use crate::canvas_wgpu::scene::draw_count::GpuDrawCount;

pub(super) fn verify(renderer: &WgpuCanvasRenderer, context: &Arc<GpuContext>, label: &str) {
    let source = o::source(renderer);
    let words = f::words(context, &source.0, &format!("{label}-source"));
    let count = o::count(renderer).expect("实际native-cap必须产生Count owner");
    verify_count(
        count,
        context,
        &words,
        &renderer.scene.draw_count_active_views,
        label,
    );
}

fn verify_count(
    count: &GpuDrawCount,
    context: &Arc<GpuContext>,
    source: &[u32],
    active: &[bool; 16],
    label: &str,
) {
    let owners = count.test_buffers();
    let raw: [Vec<u32>; 7] = std::array::from_fn(|slot| {
        f::words(context, &owners[slot].0, &format!("{label}-buffer{slot}"))
    });
    let catalog = count.catalog();
    let m = catalog.command_count as usize;
    let r = catalog.run_count as usize;
    let b = catalog.bin_count as usize;
    let maximum = context
        .indexed_indirect_count_support()
        .max_count()
        .unwrap()
        .get();
    let mut packed = vec![0; m * 16 * 5];
    let mut counts = vec![0; r * 16];
    for (view, enabled) in active.iter().enumerate() {
        if !enabled {
            continue;
        }
        for (run_id, run) in catalog.runs.iter().enumerate() {
            let first = run[0] as usize;
            let end = run[1] as usize;
            assert!(end > first + 1 && (end - first) as u64 <= u64::from(maximum));
            let mut write = view * m + first;
            for entry in &catalog.entries[first..end] {
                let offset = (view * b * 2 + entry[0] as usize) * 5;
                let row = &source[offset..offset + 5];
                if row[0] > 0 && row[1] > 0 {
                    packed[write * 5..write * 5 + 5].copy_from_slice(row);
                    write += 1;
                }
            }
            counts[view * r + run_id] = (write - (view * m + first)) as u32;
        }
    }
    // 原件和独立预期在断言前持久化；不同Context绝不比较wgpu局部句柄。
    f::json(
        &format!("{label}-packed-oracle"),
        serde_json::json!({
        "schema":"XOR_COUNT_PROGRAM_NATIVE_CAP_RAW_V1","actual_max_count":maximum,
        "catalog_max_count":catalog.max_count,"entries":m,"runs":r,"source_bins":b,
        "actual_buffer_bytes":count.buffer_sizes(),"source_args_bytes":source.len()*4,
        "active_view_mask":active,"actual_counts":raw[4],"expected_counts":counts,
        "expected_packed_words":packed,"lease_ids":owners.iter().map(|v|v.1.id()).collect::<Vec<_>>(),
        "method":"稳定过滤真实source完整五word；目的零填；非CPU回读上传"}),
    );
    assert_eq!(catalog.max_count, maximum);
    assert!(m > 64, "输入应跨过单64线程工作组");
    assert_eq!(
        raw[0],
        catalog
            .entries
            .iter()
            .flatten()
            .copied()
            .collect::<Vec<_>>()
    );
    assert_eq!(
        raw[1],
        catalog.runs.iter().flatten().copied().collect::<Vec<_>>()
    );
    for (buffer, lease) in &owners {
        assert_eq!(buffer.size(), lease.bytes());
    }
    assert_eq!(raw[3], packed, "必须保留first_instance，不替换为packed序号");
    assert_eq!(raw[4], counts, "Count与inactive view零填必须正确");
    let layout = count.layout();
    for view in 0..16 {
        let start = view * layout.params_stride as usize / 4;
        assert_eq!(
            &raw[5][start..start + 4],
            &[m as u32, r as u32, (b * 2) as u32, view as u32]
        );
    }
}
