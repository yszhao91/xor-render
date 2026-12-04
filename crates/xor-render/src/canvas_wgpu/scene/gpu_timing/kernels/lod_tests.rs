//! 真实查询解析路径的CPU合同；不创建GPU或冒称得到真实设备时间。
use super::*;

fn bytes(ticks: &[u64]) -> Vec<u8> {
    ticks.iter().flat_map(|tick| tick.to_le_bytes()).collect()
}

#[test]
fn lod_query_small_deltas_keep_integer_precision_and_actual_view_scan_level() {
    let anchor = (1_u64 << 55) + 1;
    let records = [
        KernelRecord {
            phase: GpuKernelPhase::MeshLodSelect,
            view: 15,
            level: 0,
        },
        KernelRecord {
            phase: GpuKernelPhase::MeshLodCountScan,
            view: 15,
            level: 0,
        },
        KernelRecord {
            phase: GpuKernelPhase::MeshLodScanLevels,
            view: 15,
            level: 3,
        },
        KernelRecord {
            phase: GpuKernelPhase::MeshLodScatterVisible,
            view: 15,
            level: 0,
        },
        KernelRecord {
            phase: GpuKernelPhase::MeshLodWriteArguments,
            view: 15,
            level: 0,
        },
    ];
    let data = bytes(&[
        0,
        0,
        anchor,
        anchor + 1,
        anchor + 2,
        anchor + 4,
        anchor + 5,
        anchor + 8,
        anchor + 9,
        anchor + 13,
        anchor + 14,
        anchor + 19,
    ]);
    let parent = [(ProductionPass::GpuMeshLod, anchor, anchor + 19)];
    let samples = decode(&data, 2, &records, 1_000_000.0, &parent).unwrap();
    assert_eq!(
        samples.iter().map(|s| s.duration_ms).collect::<Vec<_>>(),
        [1.0, 2.0, 3.0, 4.0, 5.0]
    );
    assert!(samples.iter().all(|sample| sample.view_index == 15));
    assert_eq!(samples[2].scan_level, 3);
    assert!(
        decode(
            &data,
            2,
            &records,
            1.0,
            &[(ProductionPass::GpuVisibility, anchor, anchor + 19)]
        )
        .is_none()
    );
}

#[test]
fn lod_rejects_unwritten_truncated_or_wrong_parent_queries() {
    let records = [KernelRecord {
        phase: GpuKernelPhase::MeshLodWriteArguments,
        view: 2,
        level: 0,
    }];
    let parent = [(ProductionPass::GpuMeshLod, 100, 200)];
    for ticks in [&[0, 0][..], &[110], &[110, 201], &[99, 110], &[120, 110]] {
        assert!(decode(&bytes(ticks), 0, &records, 1.0, &parent).is_none());
    }
    assert!(decode(&bytes(&[110, 120]), 0, &records, 1.0, &[]).is_none());
}
