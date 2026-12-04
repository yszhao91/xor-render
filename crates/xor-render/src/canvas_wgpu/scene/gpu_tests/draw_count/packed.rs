//! 黄金仅稳定筛选实际原Args五word；不复制被测prefix/scan实现。
use super::{fixture as f, *};
use crate::canvas_wgpu::scene::draw_count::GpuDrawCount;

pub(super) fn verify(
    count: &GpuDrawCount,
    context: &Arc<GpuContext>,
    source: &[u32],
    active: &[bool; 16],
    label: &str,
) -> u64 {
    let owners = count.test_buffers();
    let raw: [Vec<u32>; 7] = std::array::from_fn(|slot| {
        assert_eq!(owners[slot].0.size(), owners[slot].1.bytes());
        f::words(context, &owners[slot].0, &format!("{label}-buffer{slot}"))
    });
    let catalog = count.catalog();
    let m = catalog.command_count as usize;
    let r = catalog.run_count as usize;
    let b = catalog.bin_count as usize;
    assert!(m > 64, "实际M域必须经过高层扫描，而非仅单工作组");
    assert_eq!(catalog.max_count, 3);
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
    let mut expected_packed = vec![0; m * 16 * 5];
    let mut expected_counts = vec![0; r * 16];
    let mut active_commands = 0;
    for (view, enabled) in active.iter().enumerate() {
        if !enabled {
            continue;
        }
        for (run_id, run) in catalog.runs.iter().enumerate() {
            let first = run[0] as usize;
            let end = run[1] as usize;
            assert!((2..=3).contains(&(end - first)));
            let mut write = view * m + first;
            for entry in &catalog.entries[first..end] {
                assert_eq!(entry[1] as usize, run_id);
                let offset = (view * b * 2 + entry[0] as usize) * 5;
                let row = &source[offset..offset + 5];
                if row[0] == 0 || row[1] == 0 {
                    continue;
                }
                expected_packed[write * 5..write * 5 + 5].copy_from_slice(row);
                write += 1;
            }
            let n = write - (view * m + first);
            expected_counts[view * r + run_id] = n as u32;
            active_commands += n as u64;
        }
    }
    // 目的尾部的五word零与Count0也逐字检查，覆盖dense→sparse→all-zero旧值污染。
    assert_eq!(
        raw[3], expected_packed,
        "稳定顺序和first_instance全32位原样复制"
    );
    assert_eq!(raw[4], expected_counts, "实际Count不是CPU回读后再上传");
    let params = count.layout();
    for view in 0..16 {
        let start = view * params.params_stride as usize / 4;
        assert_eq!(
            &raw[5][start..start + 4],
            &[m as u32, r as u32, (b * 2) as u32, view as u32]
        );
        assert_eq!(
            &raw[5][start + 4..start + 28],
            bytemuck::cast_slice::<[u32; 4], u32>(&params.scan.levels)
        );
        assert!(
            raw[5][start + 28..start + params.params_stride as usize / 4]
                .iter()
                .all(|v| *v == 0)
        );
    }
    for level in 0..params.stage_count as usize {
        let start = level * params.scan_stage_stride as usize / 4;
        assert_eq!(&raw[6][start..start + 4], &[level as u32, 0, 0, 0]);
    }
    f::json(
        &format!("{label}-packed-oracle"),
        serde_json::json!({
        "schema":"XOR_DRAW_COUNT_RAW_V1","entries":m,"runs":r,"source_bins":b,
        "actual_buffer_bytes":count.buffer_sizes(),"source_args_bytes":count.test_source().0.size(),
        "lease_ids":owners.iter().map(|v|v.1.id()).collect::<Vec<_>>(),
        "active_view_mask":active,"actual_counts":raw[4],"expected_counts":expected_counts,
        "expected_packed_words":expected_packed,"active_commands":active_commands,
        "method":"稳定过滤原GPU source五word；不复刻prefix算法；逻辑费用非VRAM" }),
    );
    active_commands
}
