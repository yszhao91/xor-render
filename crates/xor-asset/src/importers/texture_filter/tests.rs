//! 手写标准期望不从生产滤波函数生成；无GPU品质或性能声明。
use super::*;
use crate::{
    TextureAlphaFilter as Alpha, TextureImportSettings, TextureMipBuildLimits,
    TextureMipRecipe as Recipe, TextureNormalY as Y,
};
#[path = "tests/mask_area.rs"]
mod mask_area;
fn filtered(
    size: [u32; 2],
    pixels: &[[u8; 4]],
    recipe: Recipe,
    srgb: bool,
    max_size: u32,
) -> crate::TexturePayload {
    let settings = TextureImportSettings {
        mip_recipe: recipe,
        srgb,
        max_size,
        ..Default::default()
    };
    let bytes: Vec<_> = pixels
        .iter()
        .flat_map(|pixel| pixel.iter().copied())
        .collect();
    let plan = FilterPlan::new(
        size,
        bytes.len() as u64,
        &settings,
        TextureMipBuildLimits::default(),
    )
    .unwrap();
    build(bytes, plan, &settings).unwrap()
}
#[test]
fn explicit_mip_work_chain_matches_independent_color_data_normal_alpha_and_npot_goldens() {
    let input = [[0, 0, 0, 255], [255, 255, 255, 255]];
    let color = Recipe::Color {
        alpha: Alpha::Independent,
    };
    let gamma = filtered([2, 1], &input, color, true, 0);
    assert_eq!(
        gamma.mips[0].rgba8.as_ref(),
        &[0, 0, 0, 255, 255, 255, 255, 255]
    );
    assert_eq!(gamma.mips[1].rgba8.as_ref(), &[188, 188, 188, 255]);
    let linear = filtered([2, 1], &input, Recipe::LinearData, false, 0);
    assert_eq!(linear.mips[1].rgba8.as_ref(), &[128, 128, 128, 255]);
    let resized = filtered([2, 1], &input, color, true, 1);
    assert_eq!(resized.mips.len(), 1);
    assert_eq!(resized.mips[0].rgba8.as_ref(), &[188, 188, 188, 255]);
    let alpha = [[255, 0, 0, 255], [0, 0, 255, 0]];
    let weighted = filtered(
        [2, 1],
        &alpha,
        Recipe::Color {
            alpha: Alpha::StraightWeighted,
        },
        true,
        0,
    );
    assert_eq!(
        weighted.mips[0].rgba8.as_ref(),
        &[255, 0, 0, 255, 0, 0, 255, 0]
    );
    assert_eq!(weighted.mips[1].rgba8.as_ref(), &[255, 0, 0, 128]);
    let independent = filtered([2, 1], &alpha, color, true, 0);
    assert_eq!(independent.mips[1].rgba8.as_ref(), &[188, 0, 188, 128]);
    let zero = filtered(
        [2, 1],
        &[[255, 0, 0, 0], [0, 255, 0, 0]],
        Recipe::Color {
            alpha: Alpha::StraightWeighted,
        },
        true,
        0,
    );
    assert_eq!(zero.mips[0].rgba8.as_ref(), &[255, 0, 0, 0, 0, 255, 0, 0]);
    assert_eq!(zero.mips[1].rgba8.as_ref(), &[0, 0, 0, 0]);
    let sparse_alpha = filtered(
        [3, 1],
        &[[255, 0, 0, 1], [0, 0, 255, 0], [0, 255, 0, 0]],
        Recipe::Color {
            alpha: Alpha::StraightWeighted,
        },
        true,
        0,
    );
    assert_eq!(sparse_alpha.mips[1].rgba8.as_ref(), &[0, 0, 0, 0]);
    let odd = filtered(
        [3, 1],
        &[[0, 0, 0, 255], [0, 0, 0, 255], [255, 0, 0, 255]],
        Recipe::LinearData,
        false,
        0,
    );
    assert_eq!(odd.mips[1].rgba8.as_ref(), &[85, 0, 0, 255]);
    let five = filtered(
        [5, 1],
        &[
            [0, 0, 0, 255],
            [0, 0, 0, 255],
            [255, 0, 0, 255],
            [0, 0, 0, 255],
            [0, 0, 0, 255],
        ],
        Recipe::LinearData,
        false,
        0,
    );
    assert_eq!(five.mips[1].rgba8.as_ref(), &[51, 0, 0, 255, 51, 0, 0, 255]);
    assert_eq!(five.mips[2].rgba8.as_ref(), &[51, 0, 0, 255]);
    // 第一生成层量化为1/0，但下一层必须消费原未量化工作值，最终为0而不是1。
    let unquantized = filtered(
        [5, 1],
        &[
            [1, 0, 0, 255],
            [1, 0, 0, 255],
            [0, 0, 0, 255],
            [0, 0, 0, 255],
            [0, 0, 0, 255],
        ],
        Recipe::LinearData,
        false,
        0,
    );
    assert_eq!(
        unquantized.mips[1].rgba8.as_ref(),
        &[1, 0, 0, 255, 0, 0, 0, 255]
    );
    assert_eq!(unquantized.mips[2].rgba8.as_ref(), &[0, 0, 0, 255]);
    let normal = Recipe::TangentNormal {
        source_y: Y::Positive,
    };
    let cancel = filtered(
        [2, 1],
        &[[255, 127, 127, 255], [0, 128, 128, 255]],
        normal,
        false,
        0,
    );
    assert_eq!(cancel.mips[1].rgba8.as_ref(), &[128, 128, 255, 255]);
    let minus = filtered(
        [1, 2],
        &[[180, 32, 240, 255], [64, 180, 220, 255]],
        Recipe::TangentNormal {
            source_y: Y::Negative,
        },
        false,
        0,
    );
    let plus = filtered(
        [1, 2],
        &[[180, 223, 240, 255], [64, 75, 220, 255]],
        normal,
        false,
        0,
    );
    assert_eq!(minus.mips, plus.mips);
    assert_eq!(
        minus.mips[0].rgba8.as_ref(),
        &[180, 223, 240, 255, 64, 75, 220, 255]
    );
    assert_eq!(
        crate::TexturePayload::decode(&minus.encode().unwrap()).unwrap(),
        minus
    );
}
#[test]
fn explicit_mip_decode_and_work_budgets_reject_before_large_buffers() {
    let settings = TextureImportSettings {
        mip_recipe: Recipe::LinearData,
        srgb: false,
        ..Default::default()
    };
    let limits = TextureMipBuildLimits {
        max_decoded_bytes: 7,
        ..Default::default()
    };
    assert!(FilterPlan::new([2, 1], 8, &settings, limits).is_err());
    let limits = TextureMipBuildLimits {
        max_working_bytes: 0,
        ..Default::default()
    };
    assert!(FilterPlan::new([1, 1], 4, &settings, limits).is_err());
    assert!(FilterPlan::new(
        [u32::MAX, u32::MAX],
        u64::MAX,
        &settings,
        TextureMipBuildLimits::default()
    )
    .is_err());
    let srgb = TextureImportSettings {
        srgb: true,
        ..settings.clone()
    };
    assert!(FilterPlan::new([1, 1], 4, &srgb, TextureMipBuildLimits::default()).is_err());
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("tiny.png");
    image::RgbaImage::from_pixel(2, 1, image::Rgba([1, 2, 3, 255]))
        .save(&path)
        .unwrap();
    let importer = crate::TextureImporter::new().with_mip_build_limits(limits);
    let error = importer.load_payload(&path, &settings).unwrap_err();
    assert!(error.to_string().contains("working"));
}
