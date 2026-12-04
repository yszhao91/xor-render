//! AA只新增4WH纹理且继承全活版本准入；不把元数据别名当真实GPU验收。
use super::FrameTargetLayout;
use crate::canvas_wgpu::resource_budget::ResourceBudget;

#[test]
fn aa_capacity_is_exactly_one_perceptual_allocation_in_all_bloom_modes() {
    assert_eq!(super::PERCEPTUAL_FORMAT.block_copy_size(None), Some(4));
    for extent in [[1, 1], [37, 19], [1920, 1080], [3840, 2160]] {
        for bloom in [false, true] {
            let base = FrameTargetLayout::new(&wgpu::Limits::default(), extent, bloom).unwrap();
            let aa = FrameTargetLayout::new_with_aa(&wgpu::Limits::default(), extent, bloom, true)
                .unwrap();
            let added = 4 * u64::from(extent[0]) * u64::from(extent[1]);
            assert_eq!(aa.logical_bytes(), base.logical_bytes() + added);
            assert_eq!(aa.spatial_aa_bytes, added);
            assert_eq!(aa.resource_count(), base.resource_count() + 1);
        }
    }
}

#[test]
fn aa_old_new_peak_must_fit_before_replacing_current_attachment() {
    let old =
        FrameTargetLayout::new_with_aa(&wgpu::Limits::default(), [64, 64], false, true).unwrap();
    let new =
        FrameTargetLayout::new_with_aa(&wgpu::Limits::default(), [80, 80], false, true).unwrap();
    let limit = old.logical_bytes() + new.logical_bytes() - 1;
    let budget = ResourceBudget::with_initial(limit, 0).0;
    let reader = budget.reserve(old.logical_bytes()).unwrap();
    assert!(budget.reserve(new.logical_bytes()).is_err());
    assert_eq!(budget.used_bytes(), old.logical_bytes());
    drop(reader);
    let next = budget.reserve(new.logical_bytes()).unwrap();
    assert_eq!(budget.used_bytes(), new.logical_bytes());
    drop(next);
    assert_eq!(budget.used_bytes(), 0);
}
