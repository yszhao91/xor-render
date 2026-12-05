//! 固定参数的获准设备边界；CPU数学不代替真实owner/命令寿命验证。
use super::*;
#[test]
fn checked_layout_uses_real_alignment_and_rejects_binding_capacity_or_offset_overflow() {
    let limits = wgpu::Limits::default();
    assert_eq!(ViewUniformLayout::plan(&limits).unwrap().bytes(), 12288);
    // ABI14 每视图768B，16B与256B都恰好整除，16个槽收12,288B。
    assert_eq!(
        ViewUniformLayout::plan(&wgpu::Limits {
            min_uniform_buffer_offset_alignment: 16,
            max_uniform_buffer_binding_size: 768,
            ..limits.clone()
        })
        .unwrap()
        .bytes(),
        12288
    );
    assert_eq!(
        ViewUniformLayout::plan(&wgpu::Limits {
            min_uniform_buffer_offset_alignment: 1024,
            ..limits.clone()
        })
        .unwrap()
        .bytes(),
        16384
    );
    for limits in [
        wgpu::Limits {
            min_uniform_buffer_offset_alignment: 0,
            ..limits.clone()
        },
        wgpu::Limits {
            min_uniform_buffer_offset_alignment: 3,
            ..limits.clone()
        },
        wgpu::Limits {
            max_uniform_buffer_binding_size: 767,
            ..limits.clone()
        },
        wgpu::Limits {
            max_buffer_size: 12287,
            ..limits.clone()
        },
        wgpu::Limits {
            min_uniform_buffer_offset_alignment: 1 << 30,
            max_buffer_size: u64::MAX,
            ..limits
        },
    ] {
        assert!(ViewUniformLayout::plan(&limits).is_err());
    }
}
