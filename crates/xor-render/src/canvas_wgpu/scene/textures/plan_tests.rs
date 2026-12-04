use super::plan::MipUploadPlan;
use crate::canvas_wgpu::CanvasRenderError;

fn limits() -> wgpu::Limits {
    wgpu::Limits {
        max_texture_dimension_2d: 16384,
        max_buffer_size: 16 * 1024 * 1024,
        ..Default::default()
    }
}

fn plan(base: [u32; 2], level: u32, payload: u64, chunk: u64) -> MipUploadPlan {
    MipUploadPlan::new(base, level, payload, &limits(), chunk).unwrap()
}

#[test]
fn npot_rectangular_mips_keep_logical_and_staged_spans_separate() {
    for (level, extent, logical) in [(0, [7, 3], 84), (1, [3, 1], 12), (2, [1, 1], 4)] {
        let mip = plan([7, 3], level, logical, 65536);
        assert_eq!(mip.extent, extent);
        assert_eq!(mip.logical_bytes, logical);
        assert_eq!(mip.stride, 256);
        assert_eq!(mip.padded_bytes, u64::from(extent[1]) * 256);
        assert_eq!(
            mip.last_row_span,
            u64::from(extent[1] - 1) * 256 + u64::from(extent[0]) * 4
        );
        assert!(mip.last_row_span <= mip.padded_bytes);
        assert!(mip.staging_bytes >= mip.padded_bytes);
    }
    let skinny = plan([1, 9], 3, 4, 65536);
    assert_eq!(skinny.extent, [1, 1]);
    let aligned = plan([64, 1], 0, 256, 65536);
    assert_eq!(aligned.last_row_span, aligned.padded_bytes);
}

#[test]
fn dimensions_level_and_payload_are_rejected_before_any_upload() {
    for (base, level, bytes) in [
        ([0, 1], 0, 0),
        ([1, 0], 0, 0),
        ([16385, 1], 0, 65540),
        ([1, 1], 1, 4),
        ([7, 3], 3, 4),
        ([7, 3], 0, 83),
    ] {
        assert!(matches!(
            MipUploadPlan::new(base, level, bytes, &limits(), 65536),
            Err(CanvasRenderError::InvalidSceneMaterial { .. })
        ));
    }
    // 第零层超过设备尺寸，即使目标 mip 已很小也不能创建这张纹理。
    assert!(MipUploadPlan::new([32768, 1], 15, 4, &limits(), 65536).is_err());
}

#[test]
fn row_padding_and_gpu_copy_abi_are_checked_against_real_chunk_limits() {
    let small = wgpu::Limits {
        max_buffer_size: 1024,
        ..limits()
    };
    // 源行 1028B，但 GPU copy 要 1280B；不能凭未 padding 的长度放行。
    assert!(matches!(
        MipUploadPlan::new([257, 1], 0, 1028, &small, 1024),
        Err(CanvasRenderError::SceneBufferCapacityExceeded {
            required_bytes: 1280,
            max_bytes: 1024,
            ..
        })
    ));
    assert!(matches!(
        MipUploadPlan::new([1, 1], 0, 4, &small, 2048),
        Err(CanvasRenderError::SceneBufferCapacityExceeded {
            required_bytes: 2048,
            max_bytes: 1024,
            ..
        })
    ));
    assert!(MipUploadPlan::new([1, 1], 0, 4, &small, 0).is_err());
    assert!(matches!(
        MipUploadPlan::new([1, 1], 0, 4, &small, 1023),
        Err(CanvasRenderError::InvalidSceneMaterial { .. })
    ));
    // 整图可以大于单 buffer 上限；每块按整行复制且每行能放入即可。
    let segmented = MipUploadPlan::new([65, 20], 0, 5200, &small, 1024).unwrap();
    assert_eq!(segmented.stride, 512);
    assert!(segmented.padded_bytes > small.max_buffer_size);
}

#[test]
fn extreme_dimensions_reject_byte_overflow_and_u32_stride_abi() {
    let large = wgpu::Limits {
        max_texture_dimension_2d: u32::MAX,
        max_buffer_size: u64::MAX,
        ..limits()
    };
    // fixture 必须先满足暂存块 4B 对齐，才能测到后面的 u32 行步长接口。
    let aligned_chunk_limit = u64::MAX - 3;
    // RGBA8 的真实块载荷先溢出；不能把 payload 不匹配或后续暂存拒绝当作通过。
    assert!(u128::from(u32::MAX).pow(2) * 4 > u128::from(u64::MAX));
    assert!(matches!(
        MipUploadPlan::new([u32::MAX, u32::MAX], 0, 0, &large, aligned_chunk_limit),
        Err(CanvasRenderError::InvalidSceneMaterial {
            reason: "纹理块行字节算术溢出"
        })
    ));
    assert!(matches!(
        MipUploadPlan::new(
            [u32::MAX, 1],
            0,
            u64::from(u32::MAX) * 4,
            &large,
            aligned_chunk_limit
        ),
        Err(CanvasRenderError::SceneBufferCapacityExceeded {
            resource: "纹理行步长",
            required_bytes: 17179869184,
            max_bytes: 4294967295,
            ..
        })
    ));
    // payload 自身仍可由 u64 表示，但逐块碎片加上 padded 图像会溢出。
    let width = (u32::MAX - 255) / 4;
    let stride = u64::from(width) * 4;
    let bytes = stride.checked_mul(u64::from(u32::MAX)).unwrap();
    assert!(matches!(
        MipUploadPlan::new([width, u32::MAX], 0, bytes, &large, stride * 2 - 4),
        Err(CanvasRenderError::InvalidSceneMaterial {
            reason: "纹理上传字节算术溢出"
        })
    ));
}

#[test]
fn fragmented_chunk_budget_contains_partial_start_and_every_crossing() {
    let mip = plan([16320, 5], 0, 16320 * 5 * 4, 65536);
    assert_eq!(mip.stride, 65280);
    assert_eq!(mip.padded_bytes, 326400);
    assert_eq!(mip.staging_bytes, 326400 + 65279 + 255 + 4 * 256);
    // 初始块仅剩 S−1B，后续完整块每块只能承接一行。
    let mut chunks = vec![
        (65536, 512),
        (65536, 0),
        (65536, 0),
        (65536, 0),
        (65536, 0),
        (65536, 0),
    ];
    assert_rows_fit(&mip, &mut chunks);
}

#[test]
fn texture_first_budget_fits_many_mips_across_adversarial_chunk_tails() {
    for chunk in [65536, 65540, 100352, 1024 * 1024] {
        let mut mips = Vec::new();
        // 不同资产尺寸交替，不能假设跨资产 stride 单调递减。
        for width in [1, 16320, 65, 9001, 257, 16383, 3, 7777] {
            for level in 0..4 {
                let extent = [(width >> level).max(1), (31_u32 >> level).max(1)];
                mips.push(plan(
                    [width, 31],
                    level,
                    u64::from(extent[0]) * u64::from(extent[1]) * 4,
                    chunk,
                ));
            }
        }
        let reserved: u64 = mips.iter().map(|mip| mip.staging_bytes).sum();
        // 比真实 prepare 更苛刻：最后一块只给精确余数，不做 64KiB 向上取整。
        let mut chunks = vec![(chunk, 0); (reserved / chunk) as usize];
        if !reserved.is_multiple_of(chunk) {
            chunks.push((reserved % chunk, 0));
        }
        for mip in &mips {
            assert_rows_fit(mip, &mut chunks);
        }
        assert!(chunks.iter().all(|(capacity, used)| used <= capacity));
    }
}

/// 独立逐行装填 oracle：不使用计划的跨块公式，也不建立 padding 图像。
fn assert_rows_fit(mip: &MipUploadPlan, chunks: &mut [(u64, u64)]) {
    let stride = u64::from(mip.stride);
    for _ in 0..mip.extent[1] {
        let mut placed = false;
        for (capacity, used) in chunks.iter_mut() {
            let offset = used.div_ceil(256) * 256;
            if offset <= *capacity && stride <= *capacity - offset {
                assert!(offset.is_multiple_of(4));
                *used = offset + stride;
                placed = true;
                break;
            }
        }
        assert!(placed, "保守预留必须容纳每一完整 GPU copy 行");
    }
}
