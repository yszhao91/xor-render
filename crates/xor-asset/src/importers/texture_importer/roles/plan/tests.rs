//! 独立尺寸和实际阶段公式，不运行大图片过滤或模拟GPU。
use super::*;
use crate::{TextureAlphaFilter, TextureNormalY};
use CompressedSource::DecodeOnly;
#[path = "imports.rs"]
mod imports;

fn normal_settings() -> [TextureImportSettings; 2] {
    [
        TextureImportSettings::default(),
        TextureImportSettings {
            mip_recipe: TextureMipRecipe::TangentNormal {
                source_y: TextureNormalY::Positive,
            },
            srgb: false,
            ..Default::default()
        },
    ]
}
fn limits(working: u64) -> TextureMipBuildLimits {
    TextureMipBuildLimits {
        max_working_bytes: working,
        ..Default::default()
    }
}
#[test]
fn atlas_2048_stage_peak_keeps_retained_and_exact_one_byte_rejection() {
    // 2048²完整RGBA链为22,369,620B，12层。10/12各有13/18B头和16B/层。
    let settings = normal_settings();
    let p = joint(
        [2048, 2048],
        16_777_216,
        true,
        DecodeOnly(8_900_156),
        &settings,
        0,
        limits(1 << 30),
    )
    .unwrap();
    let directories = 2 * std::mem::size_of::<TexturePayload>() as u64
        + 24 * std::mem::size_of::<crate::TextureMipPayload>() as u64;
    assert_eq!(p.wires, 44_739_655);
    assert_eq!(p.directories, directories);
    assert_eq!(p.decoded, 16_777_216);
    assert_eq!(p.capture, 25_681_468 + directories);
    // Legacy没有首resize；原显式role工作链+已存primary成为真正最大阶段。
    assert_eq!(p.build, 246_074_229 + directories);
    assert_eq!(p.encode, 83_890_797 + directories);
    assert_eq!(p.typed, 89_483_406 + directories);
    assert_eq!(p.peak, p.build);
    joint(
        [2048, 2048],
        16_777_216,
        true,
        DecodeOnly(8_900_156),
        &settings,
        0,
        limits(p.peak),
    )
    .unwrap();
    let error = joint(
        [2048, 2048],
        16_777_216,
        true,
        DecodeOnly(8_900_156),
        &settings,
        0,
        limits(p.peak - 1),
    )
    .unwrap_err()
    .to_string();
    for field in [
        "S=8900156",
        "R=0",
        "D=16777216",
        "capture=",
        "build=",
        "encode=",
        "typed=",
        "requested=",
        "limit=",
    ] {
        assert!(error.contains(field), "联合失败必须可归因: {error}");
    }
    // 700MiB旧owner确实收费，不卸载旧成功银行；此尺寸阶段上界可在原1GiB内。
    let retained = 700 << 20;
    let with_old = joint(
        [2048, 2048],
        16_777_216,
        true,
        DecodeOnly(8_900_156),
        &settings,
        retained,
        limits(1 << 30),
    )
    .unwrap();
    assert_eq!(with_old.peak, p.peak + retained);
    let too_much = (1 << 30) - p.peak + 1;
    assert!(
        joint(
            [2048, 2048],
            16_777_216,
            true,
            DecodeOnly(8_900_156),
            &settings,
            too_much,
            limits(1 << 30)
        )
        .is_err()
    );
}
#[test]
fn actual_arm_failure_retained_bank_stays_charged_at_exact_stage_boundary() {
    // 正式失败回执的S/R/D保持原数值，不能卸载旧bank换取准入或放大1GiB。
    let settings = [
        TextureImportSettings::default(),
        TextureImportSettings {
            mip_recipe: TextureMipRecipe::LinearData,
            srgb: false,
            ..Default::default()
        },
    ];
    let source = 6_969_161;
    let retained = 777_548_972;
    let p = joint(
        [2048, 2048],
        16_777_216,
        true,
        DecodeOnly(source),
        &settings,
        retained,
        limits(1 << 30),
    )
    .unwrap();
    let directories = 2 * std::mem::size_of::<TexturePayload>() as u64
        + 24 * std::mem::size_of::<crate::TextureMipPayload>() as u64;
    assert_eq!(p.wires, 44_739_655);
    assert_eq!(p.directories, directories);
    assert_eq!(p.capture, 801_299_445 + directories);
    // Legacy改按实际阶段后，最大项是原LinearData工作链+已存完整primary。
    assert_eq!(p.build, 1_023_623_201 + directories);
    assert_eq!(p.encode, 861_439_769 + directories);
    assert_eq!(p.typed, 867_032_378 + directories);
    assert_eq!(p.peak, p.build);
    joint(
        [2048, 2048],
        16_777_216,
        true,
        DecodeOnly(source),
        &settings,
        retained,
        limits(p.peak),
    )
    .unwrap();
    let error = joint(
        [2048, 2048],
        16_777_216,
        true,
        DecodeOnly(source),
        &settings,
        retained,
        limits(p.peak - 1),
    )
    .unwrap_err()
    .to_string();
    for field in [
        "S=6969161",
        "R=777548972",
        "D=16777216",
        &format!("requested={}", p.peak),
        &format!("limit={}", p.peak - 1),
    ] {
        assert!(error.contains(field), "实际保留与精确拒绝不能漏报：{error}");
    }
}
#[path = "source_lifetime.rs"]
mod source_lifetime;
#[test]
fn native_conversion_is_explicit_and_zero_or_overflow_never_admits() {
    let settings = normal_settings();
    // La16与RGBA8恰好都是4B/像素，但La16转换必须同时持两图，不能靠byte数猜复用。
    let rgba = joint(
        [7, 3],
        84,
        true,
        DecodeOnly(10),
        &settings,
        0,
        limits(1 << 30),
    )
    .unwrap();
    let la16 = joint(
        [7, 3],
        84,
        false,
        DecodeOnly(10),
        &settings,
        0,
        limits(1 << 30),
    )
    .unwrap();
    assert_eq!(rgba.decoded, 84);
    assert_eq!(la16.decoded, 168);
    assert_eq!(la16.capture, rgba.capture + 84);
    let small = TextureMipBuildLimits {
        max_decoded_bytes: 167,
        ..limits(1 << 30)
    };
    assert!(joint([7, 3], 84, false, DecodeOnly(10), &settings, 0, small).is_err());
    for (size, source, retained, working) in [
        ([0, 1], 0, 0, 1 << 30),
        ([1, 1], 0, 0, 0),
        ([1, 1], u64::MAX, 1, 1 << 30),
        ([1, 1], 1, u64::MAX, 1 << 30),
        ([u32::MAX, u32::MAX], 0, 0, 1 << 30),
    ] {
        assert!(
            joint(
                size,
                4,
                true,
                DecodeOnly(source),
                &settings,
                retained,
                limits(working)
            )
            .is_err()
        );
    }
    assert!(
        joint(
            [1, 1],
            3,
            true,
            DecodeOnly(0),
            &settings,
            0,
            limits(1 << 30)
        )
        .is_err()
    );
}
#[test]
fn moments_and_bc7_keep_actual_typed_copy_and_encoder_work_charged() {
    let normal = TextureImportSettings {
        normal_statistics: TextureNormalStatistics::MomentsV1,
        ..normal_settings()[1].clone()
    };
    let p = joint(
        [7, 3],
        84,
        true,
        DecodeOnly(101),
        std::slice::from_ref(&normal),
        500,
        limits(1 << 30),
    )
    .unwrap();
    // 统计decode的单面Vec→Arc临时副本不能在过滤已释放后漏记。
    assert_eq!(p.typed, 500 + 3 * p.wires + p.directories + 4096);
    let bc7 = TextureImportSettings {
        format: TextureFormat::Bc7,
        normal_statistics: TextureNormalStatistics::Disabled,
        mip_recipe: TextureMipRecipe::Color {
            alpha: TextureAlphaFilter::Independent,
        },
        srgb: true,
        ..normal
    };
    let b = joint(
        [7, 3],
        84,
        true,
        DecodeOnly(101),
        std::slice::from_ref(&bc7),
        500,
        limits(1 << 30),
    )
    .unwrap();
    assert!(b.build > p.capture);
    assert!(b.build > b.encode, "原固定BC7临时作者/块界仍收费");
    assert!(
        joint(
            [7, 3],
            84,
            true,
            DecodeOnly(101),
            &[bc7],
            500,
            limits(b.peak - 1)
        )
        .is_err()
    );
}
