//! 独立面积/颜色期望，不借生产滤波生成Oracle；保留旧版本与真实预算。
use super::*;
use crate::TextureMipProvenance;
fn recipe(cutoff: f32, factor: f32) -> Recipe {
    Recipe::Color {
        alpha: Alpha::mask_area_probability(cutoff, factor).unwrap(),
    }
}
#[test]
fn mask_area_probability_binary_source_premultiplied_gamma_and_factor_once() {
    let p = filtered(
        [2, 1],
        &[[255, 0, 0, 255], [0, 0, 255, 127]],
        recipe(0.5, 1.),
        true,
        0,
    );
    assert_eq!(p.mips[0].rgba8.as_ref(), &[255, 0, 0, 255, 0, 0, 0, 0]);
    // 面积1/2；线性预乘红1/2以sRGB存储为188，不可除回255或泄漏透明蓝。
    assert_eq!(p.mips[1].rgba8.as_ref(), &[188, 0, 0, 128]);
    let f = filtered(
        [2, 1],
        &[[255, 0, 0, 255], [255, 0, 0, 254]],
        recipe(0.5, 0.5),
        false,
        0,
    );
    assert_eq!(
        f.mips[1].rgba8.as_ref(),
        &[128, 0, 0, 128],
        "原因子只烤一次，相等边界通过"
    );
    let wire = p.encode().unwrap();
    assert_eq!(crate::TexturePayload::decode(&wire).unwrap(), p);
    assert_eq!(p.mip_provenance.unwrap().version(), 3);
    assert_eq!(p.mip_provenance.unwrap().wire_tag(), 7);
}
#[test]
fn mask_area_probability_npot_resize_preserves_area_and_preflights_exact_wire() {
    let mut pixels = vec![[0, 0, 255, 0]; 15];
    pixels[..5].fill([255, 0, 0, 255]);
    let p = filtered([3, 5], &pixels, recipe(0.5, 1.), false, 0);
    assert_eq!(p.mips.last().unwrap().rgba8.as_ref(), &[85, 0, 0, 85]);
    let resized = filtered([3, 5], &pixels, recipe(0.5, 1.), false, 1);
    assert_eq!(resized.mips[0].rgba8.as_ref(), &[85, 0, 0, 85]);
    let settings = TextureImportSettings {
        mip_recipe: recipe(0.5, 1.),
        srgb: false,
        ..Default::default()
    };
    let plan = FilterPlan::new([3, 5], 60, &settings, Default::default()).unwrap();
    assert_eq!(plan.wire_bytes, p.encode().unwrap().len() as u64);
    assert!(FilterPlan::new(
        [3, 5],
        60,
        &settings,
        TextureMipBuildLimits {
            max_working_bytes: plan.working_peak_bytes - 1,
            ..Default::default()
        }
    )
    .is_err());
}
#[test]
fn mask_area_probability_provenance_is_distinct_and_rejects_version_or_parameter_reinterpretation()
{
    let r = recipe(0.5, 0.75);
    let p = TextureMipProvenance::for_recipe(r).unwrap();
    assert_eq!(
        Recipe::from_metadata(r.metadata_value().as_deref()).unwrap(),
        r
    );
    assert!(TextureMipProvenance::v1(r).is_err());
    assert!(
        TextureMipProvenance::from_wire_coverage(3, 7, 0.5f32.to_bits(), 0.75f32.to_bits())
            .is_err()
    );
    assert!(
        TextureMipProvenance::from_wire_probability(2, 6, 0.5f32.to_bits(), 0.75f32.to_bits())
            .is_err()
    );
    assert!(
        TextureMipProvenance::from_wire_probability(3, 7, f32::NAN.to_bits(), 1f32.to_bits())
            .is_err()
    );
    assert_eq!(p.wire_parameters().unwrap()[..4], 0.5f32.to_le_bytes());
    let old = TextureMipProvenance::for_recipe(Recipe::Color {
        alpha: Alpha::cutoff_coverage(0.5, 0.75).unwrap(),
    })
    .unwrap();
    assert_eq!((old.version(), old.wire_tag()), (2, 6));
}
