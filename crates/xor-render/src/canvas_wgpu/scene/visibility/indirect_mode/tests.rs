//! CPU合同覆盖同view/kind紧密Args的边界；实际builtin/MDI由专项GPU路径验证。
use super::IndirectIndexMode;
use crate::canvas_wgpu::scene::MAX_VIEWPORTS;

#[test]
fn global_indirect_ranges_address_exact_twenty_byte_tri_and_edge_rows() {
    let mode = IndirectIndexMode::GlobalFirstInstance;
    // 模拟Args的公开20B排列，固定view=3、7个bin，读取第二段连续三行。
    let args: Vec<[u32; 5]> = (0..MAX_VIEWPORTS as u32 * 7 * 2)
        .map(|slot| [slot, 0, 0, 0, 0])
        .collect();
    for (edges, first) in [(false, 44), (true, 51)] {
        let (offset, count) = mode.indirect_range(3, 2..5, 7, edges).unwrap();
        assert_eq!(offset, u64::from(first) * 20);
        assert_eq!(count, 3);
        let words: &[u32] = bytemuck::cast_slice(&args);
        assert_eq!(words[offset as usize / 4], first);
        assert_eq!(words[(offset as usize + 40) / 4], first + 2);
    }
    assert_eq!(mode.indirect_range(MAX_VIEWPORTS - 1, 7..7, 7, true), None);
    assert_eq!(mode.indirect_range(0, 0..0, 0, false), None);
    assert_eq!(mode.base_offset(u64::MAX, u64::MAX), 0);
    assert_eq!(IndirectIndexMode::default().base_offset(44, 256), 11264);
}

#[test]
fn private_indirect_ranges_reject_legacy_and_out_of_directory_before_emission() {
    let global = IndirectIndexMode::GlobalFirstInstance;
    for (mode, view, bins) in [
        (IndirectIndexMode::PerDrawBase, 0, 0..1),
        (global, MAX_VIEWPORTS, 0..1),
        (global, 0, 0..8),
        (global, 0, std::ops::Range { start: 5, end: 4 }),
    ] {
        assert!(std::panic::catch_unwind(|| mode.indirect_range(view, bins, 7, false)).is_err());
    }
}
