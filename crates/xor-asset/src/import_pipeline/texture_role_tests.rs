//! 同原PNG三用途、旧主字节、稳定receipt和失败前联合额度/源证明。
mod area_probability;
use super::*;
use crate::{
    TextureAlphaFilter, TextureImporter, TextureMipBuildLimits, TextureMipRecipe as Recipe,
    TextureNormalY, TexturePayload,
};
use std::fs;
struct RacingImporter(TextureImporter);
impl AssetImporter for RacingImporter {
    fn extensions(&self) -> &[&str] {
        &["png"]
    }
    fn import(&self, path: &Path, options: &ImportOptions) -> XorResult<(Vec<u8>, Vec<AssetId>)> {
        self.0.import(path, options)
    }
    fn import_texture_roles(
        &self,
        path: &Path,
        options: &ImportOptions,
        root: &Path,
        request: &TextureRoleImportRequest,
    ) -> XorResult<ImportedTextureRoleOutput> {
        let result = self.0.import_texture_roles(path, options, root, request)?;
        fs::write(path, b"changed after capture").unwrap();
        Ok(result)
    }
}
#[test]
fn texture_roles_share_capture_preserve_primary_and_revision_and_reject_joint_failures() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("shared.png");
    image::RgbaImage::from_fn(4, 2, |x, _| {
        if x % 2 == 0 {
            image::Rgba([255, 64, 128, 255])
        } else {
            image::Rgba([0, 192, 255, 255])
        }
    })
    .save(&path)
    .unwrap();
    let bytes = fs::read(&path).unwrap();
    let options = ImportOptions::default();
    let plain = TextureImporter::new().import(&path, &options).unwrap().0;
    let recipes = vec![
        Recipe::Color {
            alpha: TextureAlphaFilter::Independent,
        },
        Recipe::LinearData,
        Recipe::TangentNormal {
            source_y: TextureNormalY::Positive,
        },
    ];
    let request = TextureRoleImportRequest {
        recipes: recipes.clone(),
        max_source_bytes: 4096,
        limits: TextureMipBuildLimits::default(),
        retained_source_bytes: 0,
    };
    let mut pipeline = ImportPipeline::new()
        .with_metadata_root(root.path())
        .unwrap();
    pipeline.register_importer(Arc::new(TextureImporter::new()));
    let id = AssetId::from_u64(750);
    let legacy = pipeline
        .cook_as(id, &path, &options, "texture-role/1", 4096)
        .unwrap();
    let first = pipeline
        .cook_texture_roles_as(id, &path, &options, "texture-role/1", &request)
        .unwrap();
    assert_eq!(first.imported.data, plain);
    assert_eq!(first.imported.version.get(), legacy.version.get() + 1); // 首次proof升级明确且仅一次。
    assert_eq!(
        first.imported.source_proof.as_ref().unwrap().main.bytes,
        bytes.len() as u64
    );
    assert_eq!(first.roles.len(), 3);
    let data = first
        .roles
        .iter()
        .find(|r| r.recipe == Recipe::LinearData)
        .unwrap();
    let color = first
        .roles
        .iter()
        .find(|r| matches!(r.recipe, Recipe::Color { .. }))
        .unwrap();
    assert_eq!(
        TexturePayload::decode(&data.data).unwrap().mips[1].rgba8[0],
        128
    );
    assert!(TexturePayload::decode(&color.data).unwrap().mips[1].rgba8[0] > 128);
    for role in &first.roles {
        let suffix = texture_role_asset_key(&id, role.recipe).unwrap();
        // 公共角色键必须与目录/Canvas的16位十六进制主身份配对，不能用Display。
        assert_eq!(suffix.split_once('#').unwrap().0, "asset:00000000000002ee");
        assert_eq!(
            texture_role_recipe_from_suffix(suffix.split_once('#').unwrap().1).unwrap(),
            role.recipe
        );
    }
    let subset = TextureRoleImportRequest {
        recipes: vec![Recipe::LinearData],
        ..request.clone()
    };
    // 4×2的三层RGBA为44B；10主wire105B，12用途wire110B。
    // Legacy顺序阶段含caller/base/输入clone/tmp/out/weights为4312B；显式为4492B。
    // 单role最大为105+4492=4597B；三个role最后一项为105+220+4492=4817B。
    // 以单role真实阶段峰值作为精确额度，不能沿用修正前的宽松常数。
    assert_eq!(first.imported.data.len(), 105);
    assert!(first.roles.iter().all(|role| role.data.len() == 110));
    let directory = std::mem::size_of::<TexturePayload>() as u64
        + 3 * std::mem::size_of::<crate::TextureMipPayload>() as u64;
    let single_peak = 8725 + 2 * directory;
    let joint_peak = 8945 + 4 * directory;
    assert!(joint_peak > single_peak);
    let bounded = TextureMipBuildLimits {
        max_working_bytes: single_peak,
        ..Default::default()
    };
    let one = TextureRoleImportRequest {
        limits: bounded,
        ..subset.clone()
    };
    pipeline
        .cook_texture_roles_as(id, &path, &options, "texture-role/1", &one)
        .unwrap();
    let joint = TextureRoleImportRequest {
        limits: bounded,
        ..request.clone()
    };
    let metadata_before_joint = fs::read(root.path().join(".xor/import-metadata.json")).unwrap();
    let error = pipeline
        .cook_texture_roles_as(id, &path, &options, "texture-role/1", &joint)
        .unwrap_err()
        .to_string();
    assert!(error.contains("整批primary/roles"), "{error}");
    assert!(
        error.contains(&format!("requested={joint_peak}")),
        "{error}"
    );
    assert!(error.contains(&format!("limit={single_peak}")), "{error}");
    assert_eq!(
        fs::read(root.path().join(".xor/import-metadata.json")).unwrap(),
        metadata_before_joint
    );
    let next = pipeline
        .cook_texture_roles_as(id, &path, &options, "texture-role/1", &subset)
        .unwrap();
    assert_eq!(next.imported.version, first.imported.version);
    assert_eq!(next.imported.source_proof, first.imported.source_proof);
    drop(pipeline);
    let mut pipeline = ImportPipeline::new()
        .with_metadata_root(root.path())
        .unwrap();
    pipeline.register_importer(Arc::new(TextureImporter::new()));
    let restored = pipeline
        .cook_texture_roles_as(id, &path, &options, "texture-role/1", &request)
        .unwrap();
    assert_eq!(restored.imported.version, first.imported.version);
    let persisted = fs::read(root.path().join(".xor/import-metadata.json")).unwrap();
    let mut bad = request.clone();
    bad.retained_source_bytes = 1 << 30;
    assert!(
        pipeline
            .cook_texture_roles_as(id, &path, &options, "texture-role/1", &bad)
            .is_err()
    );
    bad = request.clone();
    bad.limits.max_working_bytes = 4096;
    assert!(
        pipeline
            .cook_texture_roles_as(id, &path, &options, "texture-role/1", &bad)
            .is_err()
    );
    bad = request.clone();
    bad.recipes = vec![Recipe::LinearData; 65];
    assert!(
        pipeline
            .cook_texture_roles_as(id, &path, &options, "texture-role/1", &bad)
            .is_err()
    );
    assert_eq!(
        fs::read(root.path().join(".xor/import-metadata.json")).unwrap(),
        persisted
    );
    let mut negative = ImportOptions::default();
    negative
        .metadata
        .insert("mip_recipe".into(), "normal-y-minus-v1".into());
    assert_eq!(
        resolved_texture_role_recipe(&negative, recipes[2]).unwrap(),
        Recipe::TangentNormal {
            source_y: TextureNormalY::Negative
        }
    );
    assert!(texture_role_recipe_from_suffix("role:legacy").is_err());
    negative.metadata.insert("srgb".into(), "false".into());
    let neg = pipeline
        .cook_texture_roles_as(
            AssetId::from_u64(752),
            &path,
            &negative,
            "texture-role/1",
            &request,
        )
        .unwrap();
    let normal = neg
        .roles
        .iter()
        .find(|r| matches!(r.recipe, Recipe::TangentNormal { .. }))
        .unwrap();
    let normal = TexturePayload::decode(&normal.data).unwrap();
    assert_eq!(
        normal.mip_provenance.unwrap().recipe(),
        Recipe::TangentNormal {
            source_y: TextureNormalY::Negative
        }
    );
    assert_eq!(normal.mips[0].rgba8[1], 255 - 64);
    let persisted = fs::read(root.path().join(".xor/import-metadata.json")).unwrap();
    // 导入完成后改变真实主源：同次proof不符，不能发布成功修订/持久metadata。
    pipeline.register_importer(Arc::new(RacingImporter(TextureImporter::new())));
    let race_id = AssetId::from_u64(751);
    assert!(
        pipeline
            .cook_texture_roles_as(race_id, &path, &options, "texture-role/1", &request)
            .is_err()
    );
    assert_eq!(pipeline.get_version(&race_id), None);
    assert_eq!(
        fs::read(root.path().join(".xor/import-metadata.json")).unwrap(),
        persisted
    );
    fs::write(&path, &bytes).unwrap();
    pipeline.register_importer(Arc::new(TextureImporter::new()));
    let metadata = root.path().join(".xor/import-metadata.json");
    let backup = root.path().join(".xor/import-metadata.saved");
    fs::rename(&metadata, &backup).unwrap();
    fs::create_dir(&metadata).unwrap();
    let failed = AssetId::from_u64(753);
    assert!(
        pipeline
            .cook_texture_roles_as(failed, &path, &options, "texture-role/1", &request)
            .is_err()
    );
    assert_eq!(pipeline.get_version(&failed), None);
    assert_eq!(fs::read(&backup).unwrap(), persisted);
    fs::remove_dir(&metadata).unwrap();
    fs::rename(&backup, &metadata).unwrap();
}
