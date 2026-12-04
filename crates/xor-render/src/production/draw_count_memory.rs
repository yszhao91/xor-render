//! GPU绘制计数压缩的实际Buffer描述容量；不代表活动绘制数或物理显存。
use serde::{Deserialize, Serialize};

/// 当前七份新分配的子项；费用已包含在所属Visibility或LOD总量中。
/// 原始Args仍在原父域计费，旧版本/命令读者只由父域同一账本统计。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DrawCountBufferMemory {
    /// 已读取当前实际GPU owner；旧JSON缺字段为false，不等于测得零费用。
    pub recorded: bool,
    pub current_capacity_bytes: u64,
    /// 冷目录可压缩条目容量M，不是本帧GPU筛选后活动条目数。
    pub eligible_entries: u32,
    /// 冷目录兼容chunk容量R，不是本帧实际API调用次数。
    pub eligible_runs: u32,
    pub entries_capacity_bytes: u64,
    pub runs_capacity_bytes: u64,
    pub scratch_capacity_bytes: u64,
    pub packed_args_capacity_bytes: u64,
    pub counts_capacity_bytes: u64,
    pub params_capacity_bytes: u64,
    pub scan_stages_capacity_bytes: u64,
}

#[cfg(test)]
mod tests {
    use super::DrawCountBufferMemory;
    use crate::production::{MeshLodBufferMemory, VisibilityBufferMemory};

    #[test]
    fn draw_count_memory_preserves_capacity_subtotals_and_historical_parent_defaults() {
        let count = DrawCountBufferMemory {
            recorded: true,
            current_capacity_bytes: 8_736,
            eligible_entries: 12,
            eligible_runs: 4,
            entries_capacity_bytes: 96,
            runs_capacity_bytes: 64,
            scratch_capacity_bytes: 128,
            packed_args_capacity_bytes: 3_840,
            counts_capacity_bytes: 256,
            params_capacity_bytes: 4_096,
            scan_stages_capacity_bytes: 256,
        };
        let seven = [
            count.entries_capacity_bytes,
            count.runs_capacity_bytes,
            count.scratch_capacity_bytes,
            count.packed_args_capacity_bytes,
            count.counts_capacity_bytes,
            count.params_capacity_bytes,
            count.scan_stages_capacity_bytes,
        ];
        assert_eq!(seven.into_iter().sum::<u64>(), 8_736);
        let old = r#"{"recorded":true,"current_capacity_bytes":128,"live_capacity_bytes":2176,"retained_capacity_bytes":2048}"#;
        let visible: VisibilityBufferMemory = serde_json::from_str(old).unwrap();
        let lod: MeshLodBufferMemory = serde_json::from_str(old).unwrap();
        assert_eq!(visible.draw_count, DrawCountBufferMemory::default());
        assert_eq!(lod.draw_count, DrawCountBufferMemory::default());
        assert_eq!(lod.terrain_capacity_bytes, 0, "历史诊断没有地形分项");
        assert_eq!(visible.live_capacity_bytes, 2_176);
        assert_eq!(lod.retained_capacity_bytes, 2_048);

        let parent = VisibilityBufferMemory {
            draw_count: count,
            current_capacity_bytes: 8_864,
            live_capacity_bytes: 10_912,
            retained_capacity_bytes: 2_048,
            ..visible
        };
        let restored: VisibilityBufferMemory =
            serde_json::from_slice(&serde_json::to_vec(&parent).unwrap()).unwrap();
        assert_eq!(restored, parent);
        assert_eq!(restored.draw_count.eligible_entries, 12);
        assert_eq!(restored.draw_count.eligible_runs, 4);
        // 子项不自行分配live费用；原Args与旧owner费用仍只保存在父域。
        assert_eq!(restored.live_capacity_bytes, 10_912);
    }
}
