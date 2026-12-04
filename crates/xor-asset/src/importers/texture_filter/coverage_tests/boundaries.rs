use super::*;

#[test]
fn coverage_stage_scratch_and_v2_parameters_are_charged_at_exact_existing_limits() {
    let settings = TextureImportSettings {
        mip_recipe: recipe(0.5, 1.0),
        ..Default::default()
    };
    let plan =
        FilterPlan::new([16, 16], 1024, &settings, TextureMipBuildLimits::default()).unwrap();
    // 作者1364；全活float 32*256+40*64=10752；源1024+目录scratch4096。
    assert_eq!(plan.working_peak_bytes, 17_236);
    assert_eq!(plan.wire_bytes, 1364 + 26 + 5 * 16);
    let payload = filtered([16, 16], &[[255, 0, 0, 255]; 256], settings.mip_recipe, 0);
    assert_eq!(payload.encode().unwrap().len() as u64, plan.wire_bytes);
    let exact = TextureMipBuildLimits {
        max_working_bytes: 17_236,
        ..Default::default()
    };
    assert!(FilterPlan::new([16, 16], 1024, &settings, exact).is_ok());
    assert!(FilterPlan::new(
        [16, 16],
        1024,
        &settings,
        TextureMipBuildLimits {
            max_working_bytes: 17_235,
            ..exact
        }
    )
    .is_err());
    let resized = TextureImportSettings {
        max_size: 5,
        ..settings.clone()
    };
    let plan = FilterPlan::new([15, 7], 420, &resized, TextureMipBuildLimits::default()).unwrap();
    // resize生成base也需要8N排序：420+52+40*10+4096。
    assert_eq!(plan.working_peak_bytes, 4968);
    assert_eq!(plan.wire_bytes, 126);
    assert!(FilterPlan::new([u32::MAX; 2], u64::MAX, &settings, exact).is_err());

    let independent = TextureImportSettings {
        mip_recipe: Recipe::Color {
            alpha: Alpha::Independent,
        },
        ..settings
    };
    let old = FilterPlan::new(
        [16, 16],
        1024,
        &independent,
        TextureMipBuildLimits::default(),
    )
    .unwrap();
    assert_eq!(old.working_peak_bytes, 16_724);
    assert_eq!(old.wire_bytes, 1462);
}
