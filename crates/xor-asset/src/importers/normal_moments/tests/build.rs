use super::fixture::{moments, payload};
use crate::{
    TextureImportSettings, TextureMipBuildLimits, TextureMipRecipe, TextureNormalStatistics,
    TextureNormalY,
};

#[test]
fn direct_source_npot_resize_matches_independent_area_and_preserves_author() {
    let bytes = (0..15)
        .flat_map(|i| [40 + i * 7, 70 + i * 9, 200 + i * 2, 255])
        .collect::<Vec<_>>();
    let old = payload([5, 3], &bytes, 3, true, false);
    let mut new = payload([5, 3], &bytes, 3, true, true);
    let chain = new.normal_statistics.take().unwrap();
    assert_eq!(
        old.encode().unwrap(),
        new.encode().unwrap(),
        "统计不能改原12作者字节"
    );
    assert_eq!(chain.provenance.source_extent, [5, 3]);
    assert_eq!((chain.mips[0].width, chain.mips[0].height), (3, 1));
    assert!(chain.provenance.flags.whole_source_positive_z());
    assert_eq!(chain.provenance.source_y, TextureNormalY::Negative);
    for mip in &chain.mips {
        for y in 0..mip.height {
            for x in 0..mip.width {
                let mut expected = [0.0; 8];
                let mut total = 0.0;
                // 独立浮点矩形交叠，未借生产整数span/overlap或归一mip。
                let x0 = f64::from(x) * 5.0 / f64::from(mip.width);
                let x1 = f64::from(x + 1) * 5.0 / f64::from(mip.width);
                let y0 = f64::from(y) * 3.0 / f64::from(mip.height);
                let y1 = f64::from(y + 1) * 3.0 / f64::from(mip.height);
                for sy in 0..3 {
                    for sx in 0..5 {
                        let weight = (x1.min(f64::from(sx + 1)) - x0.max(f64::from(sx))).max(0.0)
                            * (y1.min(f64::from(sy + 1)) - y0.max(f64::from(sy))).max(0.0);
                        let i = (sy * 5 + sx) as usize * 4;
                        let mut n = [
                            f64::from(bytes[i]) / 255.0 * 2.0 - 1.0,
                            f64::from(255 - bytes[i + 1]) / 255.0 * 2.0 - 1.0,
                            f64::from(bytes[i + 2]) / 255.0 * 2.0 - 1.0,
                        ];
                        let length = n.iter().map(|v| v * v).sum::<f64>().sqrt();
                        for value in &mut n {
                            *value /= length;
                        }
                        let q = [
                            n[0],
                            n[1],
                            n[2],
                            n[0] * n[0],
                            n[1] * n[1],
                            n[0] * n[1],
                            n[0] * n[2],
                            n[1] * n[2],
                        ];
                        for (e, v) in expected.iter_mut().zip(q) {
                            *e += v * weight;
                        }
                        total += weight;
                    }
                }
                let actual = moments(mip, (y * mip.width + x) as usize);
                for (a, e) in actual.into_iter().zip(expected) {
                    assert!((a - e / total).abs() <= crate::NORMAL_MOMENT_HALF_ERROR + 1e-12);
                }
            }
        }
    }
    chain.validate().unwrap();
}

#[test]
fn normalized_mip_cannot_recover_variance_and_cancelling_mean_is_legal() {
    let dispersed = payload(
        [2, 1],
        &[255, 128, 255, 255, 0, 127, 255, 255],
        0,
        false,
        true,
    );
    let constant = payload(
        [2, 1],
        &[128, 128, 255, 255, 128, 128, 255, 255],
        0,
        false,
        true,
    );
    assert_eq!(dispersed.mips[1].rgba8, constant.mips[1].rgba8);
    let a = dispersed.normal_statistics.as_ref().unwrap();
    let b = constant.normal_statistics.as_ref().unwrap();
    assert!(moments(&a.mips[1], 0)[3] > moments(&b.mips[1], 0)[3] + 0.4);
    assert!(!a.provenance.flags.constant_direction());
    assert!(b.provenance.flags.constant_direction());
    let cancelled = payload([2, 1], &[0, 0, 0, 255, 255, 255, 255, 255], 0, false, true);
    let c = cancelled.normal_statistics.as_ref().unwrap();
    assert_eq!(moments(&c.mips[1], 0)[..3], [0.0; 3]);
    assert!(c.provenance.flags.has_incoherent_mip());
    assert!(!c.provenance.flags.whole_source_positive_z());
    assert!(!c.provenance.flags.whole_source_negative_z());
    c.validate().unwrap();
    assert!(
        payload([1, 3], &[20, 40, 80, 255].repeat(3), 0, false, true)
            .normal_statistics
            .unwrap()
            .provenance
            .flags
            .whole_source_negative_z()
    );
}

#[test]
fn explicit_recipe_and_joint_working_budget_reject_before_source_allocation() {
    let mut settings = TextureImportSettings {
        srgb: false,
        mip_recipe: TextureMipRecipe::TangentNormal {
            source_y: TextureNormalY::Positive,
        },
        normal_statistics: TextureNormalStatistics::MomentsV1,
        ..Default::default()
    };
    let plan = crate::importers::texture_filter::FilterPlan::new(
        [37, 19],
        37 * 19 * 4,
        &settings,
        TextureMipBuildLimits::default(),
    )
    .unwrap();
    let limits = TextureMipBuildLimits {
        max_decoded_bytes: 1 << 30,
        max_working_bytes: plan.working_peak_bytes - 1,
    };
    assert!(crate::importers::texture_filter::FilterPlan::new(
        [37, 19],
        37 * 19 * 4,
        &settings,
        limits
    )
    .is_err());
    settings.normal_statistics = TextureNormalStatistics::Disabled;
    assert!(crate::importers::texture_filter::FilterPlan::new(
        [37, 19],
        37 * 19 * 4,
        &settings,
        limits
    )
    .is_ok());
    assert!(TextureNormalStatistics::MomentsV1
        .validate_recipe(TextureMipRecipe::LinearData, false)
        .is_err());
    assert!(TextureNormalStatistics::MomentsV1
        .validate_recipe(settings.mip_recipe, true)
        .is_err());
    assert!(TextureNormalStatistics::from_metadata(Some("guess-normal")).is_err());
    assert!(crate::importers::texture_filter::FilterPlan::new(
        [u32::MAX, u32::MAX],
        u64::MAX,
        &settings,
        TextureMipBuildLimits::default()
    )
    .is_err());
}
