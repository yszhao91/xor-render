use super::super::upload_plan::plan_source_rows;
use crate::canvas_wgpu::{CanvasRenderError, uploads::EnvironmentSourceRows};

#[test]
fn partial_npot_rows_preserve_full_extent_origin_tight_span_and_padded_copy() {
    let limits = wgpu::Limits::default();
    for (extent, range) in [
        ([258, 129], 127..129),
        ([37, 19], 3..4),
        ([1, 1], 0..1),
        ([4096, 2048], 256..512),
    ] {
        let full_bytes = u64::from(extent[0]) * u64::from(extent[1]) * 8;
        let plan =
            plan_source_rows(extent, range.clone(), full_bytes, &limits, 16 * 1024 * 1024).unwrap();
        let row = u64::from(extent[0]) * 8;
        let stride = row.div_ceil(256) * 256;
        let count = range.end - range.start;
        assert_eq!(plan.full_extent, extent);
        assert_eq!(
            plan.source_range,
            (u64::from(range.start) * row) as usize..(u64::from(range.end) * row) as usize
        );
        assert_eq!((plan.origin_y, plan.row_count), (range.start, count));
        assert_eq!(plan.logical_bytes, row * u64::from(count));
        assert_eq!(plan.padded_bytes, stride * u64::from(count));
        assert_eq!(u64::from(plan.stride), stride);
        let data = vec![0_u8; plan.logical_bytes as usize];
        let actual = EnvironmentSourceRows {
            full_extent: extent,
            origin_y: range.start,
            row_count: count,
            data: &data,
        };
        assert_eq!(actual.padded_bytes().unwrap(), plan.padded_bytes);
        assert_eq!(
            actual.source_byte_range().unwrap(),
            plan.source_range.start as u64..plan.source_range.end as u64
        );
        actual.validate(16 * 1024 * 1024).unwrap();
    }
}

#[test]
fn row_fragment_budget_includes_alignment_and_chunk_tail_with_odd_device_limit() {
    let limits = wgpu::Limits {
        max_buffer_size: 65_541,
        ..Default::default()
    };
    let plan = plan_source_rows([258, 129], 0..129, 258 * 129 * 8, &limits, 65_540).unwrap();
    // 独立公式：stride2304，每块28行、尾1028B，129行需要4次跨块。
    assert_eq!(plan.stride, 2304);
    assert_eq!(plan.padded_bytes, 2304 * 129);
    assert_eq!(plan.staging_bytes, 2304 * 129 + 2303 + 255 + 1028 * 4);
    assert!(plan_source_rows([258, 129], 0..129, 258 * 129 * 8, &limits, 65_541).is_err());
    assert!(plan_source_rows([258, 129], 0..129, 258 * 129 * 8, &limits, 65_544).is_err());
}

#[test]
fn invalid_extent_range_payload_chunk_and_stride_fail_before_slicing() {
    let limits = wgpu::Limits::default();
    for (extent, rows, len, chunk) in [
        ([0, 1], 0..1, 0, 65_536),
        ([1, 0], 0..1, 0, 65_536),
        ([1, 1], 0..0, 8, 65_536),
        ([1, 1], 1..1, 8, 65_536),
        ([1, 1], 0..2, 8, 65_536),
        ([1, 1], 0..1, 7, 65_536),
        ([1, 1], 0..1, 8, 0),
        ([4096, 2048], 0..1, 4096 * 2048 * 8, 32_764),
        ([1, 1], 0..1, 8, limits.max_buffer_size + 4),
    ] {
        assert!(plan_source_rows(extent, rows, len, &limits, chunk).is_err());
    }
    let limited = wgpu::Limits {
        max_texture_dimension_2d: 128,
        ..Default::default()
    };
    assert!(plan_source_rows([258, 129], 127..129, 258 * 129 * 8, &limited, 65_536).is_err());
    let huge = wgpu::Limits {
        max_texture_dimension_2d: u32::MAX,
        max_buffer_size: u64::MAX,
        ..Default::default()
    };
    assert_eq!(
        plan_source_rows([u32::MAX, u32::MAX], 0..1, 0, &huge, u64::MAX - 3).unwrap_err(),
        CanvasRenderError::EnvironmentCapacityOverflow
    );
    assert!(
        plan_source_rows(
            [u32::MAX, 1],
            0..1,
            u64::from(u32::MAX) * 8,
            &huge,
            u64::MAX - 3
        )
        .is_err()
    );
}
