//! 扩展目录同活的真实类型容量进入原每阶段计划，硬限没有放大。
use super::*;
use CompressedSource::DecodeOnly;

#[test]
fn sixty_four_role_directories_are_charged_and_exact_peak_is_enforced() {
    let count = crate::import_pipeline::MAX_TEXTURE_ROLES_PER_SOURCE;
    let mut settings = Vec::with_capacity(count + 1);
    settings.push(TextureImportSettings::default());
    settings.extend((0..count).map(|n| TextureImportSettings {
        mip_recipe: TextureMipRecipe::Color {
            alpha: crate::TextureAlphaFilter::cutoff_coverage((n + 1) as f32 / 128., 1.).unwrap(),
        },
        ..Default::default()
    }));
    let p = joint(
        [8, 4],
        128,
        true,
        DecodeOnly(220),
        &settings,
        97,
        Default::default(),
    )
    .unwrap();
    let extra = (count - 3) as u64
        * (std::mem::size_of::<TextureMipRecipe>()
            + std::mem::size_of::<TextureImportSettings>()
            + std::mem::size_of::<ImportedTextureRole>()) as u64;
    assert_eq!(
        super::super::payload_plan::extra_role_directory(4).unwrap(),
        0
    );
    assert_eq!(
        super::super::payload_plan::extra_role_directory(settings.len()).unwrap(),
        extra
    );
    assert_eq!(p.capture, 97 + 220 + 128 + p.directories + 4096 + extra);
    assert_eq!(p.typed, 97 + 2 * p.wires + p.directories + 4096 + extra);
    for working in [p.peak, p.peak - 1] {
        let result = joint(
            [8, 4],
            128,
            true,
            DecodeOnly(220),
            &settings,
            97,
            TextureMipBuildLimits {
                max_working_bytes: working,
                ..Default::default()
            },
        );
        assert_eq!(result.is_ok(), working == p.peak);
    }
}
