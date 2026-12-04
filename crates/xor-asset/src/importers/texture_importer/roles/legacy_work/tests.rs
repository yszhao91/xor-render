//! 固定版本实际分配形状、转移生命周期及原Legacy作者字节合同。
use super::*;
use crate::{
    verify_imported_source_proof, AssetImporter, ImportOptions, TextureImporter,
    TextureMipBuildLimits, TextureMipRecipe, TextureRoleImportRequest,
};

#[test]
fn sequential_lanczos_keeps_input_prefix_float_output_and_publication_copy() {
    // 第一层：caller16MiB+prefix16MiB+clone16MiB+vertical32MiB+out4MiB。
    // ws增长旧+新全轴保守24KiB，另保留原4KiB；后续层/publish都更小。
    assert_eq!(
        peak([2048, 2048], [2048, 2048], false, true).unwrap(),
        88_109_056
    );
    assert_eq!(peak([4, 2], [4, 2], false, true).unwrap(), 4312);
    // vertical先执行，portrait的tmp为3×3×16，landscape为7×1×16，不能用目标面积。
    assert_eq!(peak([3, 7], [3, 7], false, true).unwrap(), 4588);
    assert_eq!(peak([7, 3], [7, 3], false, true).unwrap(), 4556);
    // 1×1虽没有过滤，generate=true调用者仍借base；Vec→Arc不是免费转移。
    assert_eq!(peak([1, 1], [1, 1], false, true).unwrap(), 4108);
    assert_eq!(peak([1, 1], [1, 1], false, false).unwrap(), 4104);
}

#[test]
fn first_resize_and_extreme_aspect_charge_real_weights_and_reject_overflow() {
    assert_eq!(peak([7, 3], [3, 1], true, false).unwrap(), 4388);
    assert_eq!(peak([3, 7], [1, 3], true, false).unwrap(), 4420);
    // 65536×1→1×1持262144输入+1048576 float+786432 weights+4输出+4096。
    assert_eq!(peak([65536, 1], [1, 1], true, false).unwrap(), 2_101_252);
    // f32尺寸恰好取回原值时image直接copy，无纵向浮点图，但输入/输出仍同时在场。
    assert_eq!(peak([7, 3], [7, 3], true, false).unwrap(), 4264);
    for (source, base) in [
        ([0, 1], [1, 1]),
        ([1, 1], [1, 0]),
        ([u32::MAX, u32::MAX], [1, 1]),
        ([1, 1], [u32::MAX, u32::MAX]),
    ] {
        assert!(peak(source, base, true, true).is_err());
    }
}

#[test]
fn real_legacy_npot_resize_and_no_mip_keep_original_wire_and_source_proof() {
    let root = tempfile::tempdir().unwrap();
    let importer = TextureImporter::new();
    for (case, width, height, max_size, mips, base) in [
        (0, 7, 3, 3, true, [3, 1]),
        (1, 3, 7, 3, false, [1, 3]),
        (2, 1, 7, 0, true, [1, 7]),
        (3, 1, 1, 0, false, [1, 1]),
    ] {
        let path = root.path().join(format!("legacy-{case}.png"));
        image::RgbaImage::from_fn(width, height, |x, y| {
            image::Rgba([(x * 17 + y * 7) as u8, 90, 180, (255 - x * 5) as u8])
        })
        .save(&path)
        .unwrap();
        let mut options = ImportOptions::default();
        options
            .metadata
            .insert("max_size".into(), max_size.to_string());
        options
            .metadata
            .insert("generate_mipmaps".into(), mips.to_string());
        // 原single Legacy入口与images/encoding未修改，是迁移后的完整byte回归对照。
        let settings = crate::TextureImportSettings {
            max_size,
            generate_mipmaps: mips,
            ..Default::default()
        };
        let original = importer.load_payload(&path, &settings).unwrap();
        assert_eq!([original.mips[0].width, original.mips[0].height], base);
        if !mips {
            assert_eq!(original.mips.len(), 1);
        }
        let request = TextureRoleImportRequest {
            recipes: vec![TextureMipRecipe::LinearData],
            max_source_bytes: 1 << 20,
            limits: TextureMipBuildLimits {
                max_decoded_bytes: 1 << 20,
                max_working_bytes: 1 << 20,
            },
            retained_source_bytes: 0,
        };
        let actual = importer
            .import_texture_roles(&path, &options, root.path(), &request)
            .unwrap();
        assert_eq!(actual.primary.data, original.encode().unwrap());
        verify_imported_source_proof(
            root.path(),
            &path,
            actual.primary.source_proof.as_ref().unwrap(),
            1 << 20,
        )
        .unwrap();
    }
}
