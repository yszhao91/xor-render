use super::*;

fn limits() -> wgpu::Limits {
    wgpu::Limits {
        max_texture_dimension_2d: u32::MAX,
        ..Default::default()
    }
}

fn bytes(extent: [u32; 2], mips: u32) -> u64 {
    ResidentTextureLayout::new(&limits(), extent, mips, wgpu::TextureFormat::Rgba8Unorm)
        .unwrap()
        .logical_bytes
}

#[test]
fn rectangle_npot_short_chains_and_exact_mip_capacity() {
    assert_eq!(bytes([1, 1], 1), 4);
    assert_eq!(bytes([37, 19], 1), 2812);
    assert_eq!(bytes([37, 19], 2), 3460);
    assert_eq!(bytes([37, 19], 6), 3648);
    assert_eq!(bytes([64, 64], 7), 21844);
    assert_eq!(bytes([96, 96], 7), 49144);
    assert_eq!(bytes([3840, 2160], 12), 44236220);
    assert_eq!(bytes([4096, 4096], 13), 89478484);
}

#[test]
fn independent_u128_oracle_checks_both_rgba8_formats() {
    for extent in [[1_u32, 17], [17, 1], [37, 19], [255, 128], [4096, 4095]] {
        for levels in 1..=u32::BITS - extent[0].max(extent[1]).leading_zeros() {
            let [mut w, mut h] = extent.map(u128::from);
            let mut oracle = 0;
            for _ in 0..levels {
                oracle += 4 * w * h;
                w = (w / 2).max(1);
                h = (h / 2).max(1);
            }
            for format in [
                wgpu::TextureFormat::Rgba8Unorm,
                wgpu::TextureFormat::Rgba8UnormSrgb,
            ] {
                let layout = ResidentTextureLayout::new(&limits(), extent, levels, format).unwrap();
                assert_eq!(u128::from(layout.logical_bytes), oracle);
                assert_eq!(layout.extent, extent);
                assert_eq!(layout.mip_count, levels);
                assert_eq!(layout.format, format);
            }
        }
    }
}

#[test]
fn zero_extra_mips_unsupported_format_and_device_axes_are_rejected() {
    let device = wgpu::Limits {
        max_texture_dimension_2d: 37,
        ..limits()
    };
    for (extent, count) in [
        ([0, 1], 1),
        ([1, 0], 1),
        ([1, 1], 0),
        ([1, 1], 2),
        ([37, 19], 7),
        ([38, 19], 1),
        ([19, 38], 1),
    ] {
        assert!(matches!(
            ResidentTextureLayout::new(&device, extent, count, wgpu::TextureFormat::Rgba8Unorm),
            Err(CanvasRenderError::InvalidSceneMaterial { .. })
        ));
    }
    assert_eq!(
        ResidentTextureLayout::new(&device, [37, 19], 6, wgpu::TextureFormat::Rgba8Unorm)
            .unwrap()
            .logical_bytes,
        3648
    );
    assert!(matches!(
        ResidentTextureLayout::new(&limits(), [1, 1], 1, wgpu::TextureFormat::Rgba16Float),
        Err(CanvasRenderError::InvalidSceneMaterial { .. })
    ));
}

#[test]
fn single_texture_total_and_live_plus_new_cannot_wrap() {
    assert_eq!(
        ResidentTextureLayout::new(
            &limits(),
            [u32::MAX, u32::MAX],
            1,
            wgpu::TextureFormat::Rgba8Unorm
        )
        .unwrap_err(),
        CanvasRenderError::TextureResourceCapacityOverflow
    );
    assert_eq!(
        checked_capacity_sum(u64::MAX - 3, 4).unwrap_err(),
        CanvasRenderError::TextureResourceCapacityOverflow
    );
    let (budget, _owner) = ResourceBudget::with_initial(u64::MAX, u64::MAX - 1);
    assert!(matches!(
        reserve(&budget, 4),
        Err(CanvasRenderError::TextureResourceCapacityOverflow)
    ));
    assert_eq!(budget.used_bytes(), u64::MAX - 1);
}

#[test]
fn default_one_gib_holds_five_slot_old_and_new_but_not_twelve_4k_images() {
    let image = bytes([4096, 4096], 13);
    let (budget, _zero) = ResourceBudget::with_initial(1 << 30, 0);
    let ten = reserve(&budget, FALLBACK_CAPACITY_BYTES + 10 * image).unwrap();
    assert_eq!(budget.used_bytes(), 894785108);
    drop(ten);
    assert_eq!(budget.used_bytes(), 0);
    assert!(matches!(
        reserve(&budget, FALLBACK_CAPACITY_BYTES + 12 * image),
        Err(CanvasRenderError::GpuResourceBudgetExceeded {
            requested_bytes: 1073742076,
            ..
        })
    ));
    assert_eq!(budget.used_bytes(), 0);
}
