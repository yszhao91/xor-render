//! 有序压缩使用固定 64 元素分块及逐级块和；容量由目录建立时确定，逐帧不做 CPU 可见性。
pub(in crate::canvas_wgpu::scene) const MAX_LEVELS: usize = 6;

#[derive(Clone)]
pub(in crate::canvas_wgpu::scene) struct ScanLayout {
    /// offset/count 保持 u32 Shader ABI；剩余分量保留为零。
    pub(in crate::canvas_wgpu::scene) levels: [[u32; 4]; MAX_LEVELS],
    pub(in crate::canvas_wgpu::scene) count: usize,
    pub(in crate::canvas_wgpu::scene) bytes: u64,
}

impl ScanLayout {
    pub(in crate::canvas_wgpu::scene) fn new(candidates: u32) -> Self {
        let mut levels = [[0; 4]; MAX_LEVELS];
        let mut count = 0;
        let mut items = candidates;
        let mut offset = 0;
        while items > 0 {
            assert!(count < MAX_LEVELS, "u32 候选空间必须能装入冻结的扫描层级");
            levels[count] = [offset, items, 0, 0];
            offset += items;
            count += 1;
            if items <= 64 {
                break;
            }
            items = items.div_ceil(64);
        }
        Self {
            levels,
            count,
            bytes: (u64::from(offset) * 4).max(4),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scan_layout_ends_at_one_workgroup_and_all_level_ranges_are_disjoint() {
        for n in [
            0,
            1,
            63,
            64,
            65,
            4095,
            4096,
            4097,
            65537,
            1_000_000,
            u32::MAX / 16,
        ] {
            let layout = ScanLayout::new(n);
            if n == 0 {
                assert_eq!(layout.count, 0);
                continue;
            }
            assert_eq!(layout.levels[0], [0, n, 0, 0]);
            assert!(layout.levels[layout.count - 1][1] <= 64);
            for pair in layout.levels[..layout.count].windows(2) {
                assert_eq!(pair[1][0], pair[0][0] + pair[0][1]);
                assert_eq!(pair[1][1], pair[0][1].div_ceil(64));
            }
        }
    }
}
