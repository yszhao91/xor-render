//! 真PNG沿原Importer与源证明；原单用途作为算法不变的字节回归对照。
use super::*;
use crate::{AssetImporter, TextureRoleImportRequest, verify_imported_source_proof};
use CompressedSource::DecodeOnly;
use std::path::Path;

fn request() -> TextureRoleImportRequest {
    TextureRoleImportRequest {
        recipes: vec![
            TextureMipRecipe::Color {
                alpha: TextureAlphaFilter::Independent,
            },
            TextureMipRecipe::LinearData,
            TextureMipRecipe::TangentNormal {
                source_y: TextureNormalY::Negative,
            },
        ],
        max_source_bytes: 1 << 20,
        limits: limits(1 << 30),
        retained_source_bytes: 0,
    }
}
#[test]
fn same_source_roles_keep_npot_wire_and_proof_across_rgba_rgb_and_gray() {
    let root = tempfile::tempdir().unwrap();
    for name in ["rgba", "rgb", "gray"] {
        let path = root.path().join(format!("{name}.png"));
        match name {
            "rgba" => image::RgbaImage::from_fn(7, 3, |x, y| {
                image::Rgba([128, (90 + x + y) as u8, 240, 255])
            })
            .save(&path)
            .unwrap(),
            "rgb" => {
                image::RgbImage::from_fn(7, 3, |x, y| image::Rgb([128, (90 + x + y) as u8, 240]))
                    .save(&path)
                    .unwrap()
            }
            _ => image::GrayImage::from_fn(7, 3, |x, y| image::Luma([(180 + x + y) as u8]))
                .save(&path)
                .unwrap(),
        }
        assert_import(root.path(), &path);
    }
}
fn assert_import(root: &Path, path: &Path) {
    let importer = TextureImporter::new();
    let mut options = ImportOptions::default();
    options.metadata.insert("max_size".into(), "5".into());
    let request = request();
    let expected = request.resolved_recipes(&options).unwrap();
    let output = importer
        .import_texture_roles(path, &options, root, &request)
        .unwrap();
    let primary_settings = importer.get_settings(&options, false).unwrap();
    let primary = importer.load_payload(path, &primary_settings).unwrap();
    assert_eq!(output.primary.data, primary.encode().unwrap());
    assert_eq!(output.roles.len(), 3);
    for (role, recipe) in output.roles.iter().zip(expected) {
        assert_eq!(role.recipe, recipe);
        let settings = TextureImportSettings {
            mip_recipe: recipe,
            srgb: matches!(recipe, TextureMipRecipe::Color { .. }),
            ..primary_settings.clone()
        };
        let reference = importer.load_payload(path, &settings).unwrap();
        assert_eq!(role.data, reference.encode().unwrap());
        let actual = TexturePayload::decode(&role.data).unwrap();
        assert_eq!(actual, reference);
        assert_eq!((actual.mips[0].width, actual.mips[0].height), (5, 2));
    }
    let proof = output.primary.source_proof.unwrap();
    verify_imported_source_proof(root, path, &proof, 1 << 20).unwrap();
    let bytes = std::fs::read(path).unwrap();
    assert_eq!(proof.main.bytes, bytes.len() as u64);
    // 真源突变必须使原证明拒绝；不换Proof摘要实现。
    let mut mutated = bytes;
    let last = mutated.len() - 1;
    mutated[last] ^= 1;
    std::fs::write(path, &mutated).unwrap();
    assert!(verify_imported_source_proof(root, path, &proof, 1 << 20).is_err());
}
#[test]
fn real_role_batch_exact_working_and_source_limits_reject_before_outputs() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("small.png");
    image::RgbaImage::from_pixel(7, 3, image::Rgba([128, 150, 240, 255]))
        .save(&path)
        .unwrap();
    let importer = TextureImporter::new();
    let options = ImportOptions::default();
    let mut request = request();
    let primary = TextureImportSettings::default();
    let mut settings = vec![primary.clone()];
    for recipe in request.resolved_recipes(&options).unwrap() {
        settings.push(TextureImportSettings {
            mip_recipe: recipe,
            srgb: matches!(recipe, TextureMipRecipe::Color { .. }),
            ..primary.clone()
        });
    }
    let source = std::fs::metadata(&path).unwrap().len();
    let plan = joint(
        [7, 3],
        84,
        true,
        DecodeOnly(source),
        &settings,
        1234,
        limits(1 << 30),
    )
    .unwrap();
    request.retained_source_bytes = 1234;
    request.limits = limits(plan.peak);
    importer
        .import_texture_roles(&path, &options, root.path(), &request)
        .unwrap();
    request.limits.max_working_bytes -= 1;
    assert!(
        importer
            .import_texture_roles(&path, &options, root.path(), &request)
            .unwrap_err()
            .to_string()
            .contains("整批primary/roles")
    );
    request.limits = limits(1 << 30);
    request.max_source_bytes = source - 1;
    assert!(
        importer
            .import_texture_roles(&path, &options, root.path(), &request)
            .is_err()
    );
}
