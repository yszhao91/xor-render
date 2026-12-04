//! 同来源多裁剪配方仍走真实PNG、原Cook与持久缓存；数量门不能替代联合字节门。
use super::*;
use crate::{TextureAlphaFilter as Alpha, TextureMipRecipe as Recipe, TextureNormalY};
use std::fs;

fn coverage(index: usize) -> Recipe {
    Recipe::Color {
        alpha: Alpha::cutoff_coverage((index + 1) as f32 / 128., 1.).unwrap(),
    }
}
fn request(recipes: Vec<Recipe>) -> TextureRoleImportRequest {
    TextureRoleImportRequest {
        recipes,
        max_source_bytes: 4096,
        limits: Default::default(),
        retained_source_bytes: 0,
    }
}
fn open_pipeline(root: &Path) -> ImportPipeline {
    let mut pipeline = ImportPipeline::new().with_metadata_root(root).unwrap();
    pipeline.register_importer(Arc::new(crate::TextureImporter::new()));
    pipeline
}
fn png(path: &Path) {
    image::RgbaImage::from_fn(8, 4, |x, y| {
        image::Rgba([
            90 + (x * 12) as u8,
            150,
            240,
            [32, 100, 190, 255][(y % 4) as usize],
        ])
    })
    .save(path)
    .unwrap();
}

#[test]
fn multi_cutoff_color_data_normal_roles_reopen_without_producer_and_keep_primary() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mixed.png");
    png(&path);
    let options = ImportOptions::default();
    let plain = crate::TextureImporter::new()
        .import(&path, &options)
        .unwrap()
        .0;
    let mut recipes = vec![
        Recipe::Color {
            alpha: Alpha::Independent,
        },
        Recipe::LinearData,
        Recipe::TangentNormal {
            source_y: TextureNormalY::Positive,
        },
    ];
    recipes.extend([coverage(31), coverage(63), coverage(95)]);
    recipes.push(Recipe::Color {
        alpha: Alpha::cutoff_coverage(0.5, 0.5).unwrap(),
    });
    let request = request(recipes.clone());
    let id = AssetId::from_u64(788);
    let pipeline = open_pipeline(dir.path());
    let first = pipeline
        .cook_or_reuse_texture_roles_as(id, &path, &options, "multi-recipe/1", &request)
        .unwrap();
    assert_eq!(first.imported.data, plain);
    assert_eq!(first.roles.len(), recipes.len());
    let proof = first.imported.source_proof.as_ref().unwrap();
    verify_imported_source_proof(dir.path(), &path, proof, 4096).unwrap();
    let keys = recipes
        .iter()
        .map(|&recipe| texture_role_asset_key(&id, recipe).unwrap())
        .collect::<std::collections::HashSet<_>>();
    assert_eq!(keys.len(), recipes.len());
    for role in &first.roles {
        let typed = crate::TexturePayload::decode(&role.data).unwrap();
        assert_eq!(typed.mip_provenance.unwrap().recipe(), role.recipe);
        assert_eq!(typed.srgb, matches!(role.recipe, Recipe::Color { .. }));
    }
    assert_eq!(pipeline.cook_artifact_cache_stats().producer_calls, 1);
    assert_eq!(pipeline.cook_artifact_cache_stats().writes, 1);
    drop(pipeline);
    let reopened = open_pipeline(dir.path());
    let next = reopened
        .cook_or_reuse_texture_roles_as(id, &path, &options, "multi-recipe/1", &request)
        .unwrap();
    assert_eq!(next.imported.data, first.imported.data);
    assert_eq!(next.imported.version, first.imported.version);
    assert_eq!(next.imported.source_proof, first.imported.source_proof);
    for old in &first.roles {
        assert_eq!(
            next.roles
                .iter()
                .find(|r| r.recipe == old.recipe)
                .unwrap()
                .data,
            old.data
        );
    }
    assert_eq!(reopened.cook_artifact_cache_stats().producer_calls, 0);
    assert_eq!(reopened.cook_artifact_cache_stats().hits, 1);
    let metadata = fs::read(dir.path().join(".xor/import-metadata.json")).unwrap();
    let denied = TextureRoleImportRequest {
        retained_source_bytes: 1 << 30,
        ..request
    };
    assert!(reopened
        .cook_or_reuse_texture_roles_as(id, &path, &options, "multi-recipe/1", &denied)
        .is_err());
    assert_eq!(reopened.get_version(&id), Some(first.imported.version));
    assert_eq!(
        fs::read(dir.path().join(".xor/import-metadata.json")).unwrap(),
        metadata
    );
}

#[test]
fn sixty_four_actual_recipes_persist_and_sixty_fifth_union_cannot_publish() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("limit.png");
    png(&path);
    let id = AssetId::from_u64(789);
    let options = ImportOptions::default();
    let all = request((0..MAX_TEXTURE_ROLES_PER_SOURCE).map(coverage).collect());
    let pipeline = open_pipeline(dir.path());
    let first = pipeline
        .cook_or_reuse_texture_roles_as(id, &path, &options, "multi-recipe/1", &all)
        .unwrap();
    assert_eq!(first.roles.len(), MAX_TEXTURE_ROLES_PER_SOURCE);
    assert_eq!(pipeline.cook_artifact_cache_stats().writes, 1);
    drop(pipeline);
    let reopened = open_pipeline(dir.path());
    let restored = reopened
        .cook_or_reuse_texture_roles_as(id, &path, &options, "multi-recipe/1", &all)
        .unwrap();
    assert_eq!(restored.roles.len(), MAX_TEXTURE_ROLES_PER_SOURCE);
    assert_eq!(restored.imported.version, first.imported.version);
    assert_eq!(reopened.cook_artifact_cache_stats().producer_calls, 0);
    let metadata = fs::read(dir.path().join(".xor/import-metadata.json")).unwrap();
    // 请求自身超额与已验证旧目录+新增一项都必须拒绝，不能截掉旧用途或重新发布。
    let overflow = request((0..=MAX_TEXTURE_ROLES_PER_SOURCE).map(coverage).collect());
    assert!(reopened
        .cook_or_reuse_texture_roles_as(id, &path, &options, "multi-recipe/1", &overflow)
        .is_err());
    let union = request(vec![coverage(MAX_TEXTURE_ROLES_PER_SOURCE)]);
    let error = reopened
        .cook_or_reuse_texture_roles_as(id, &path, &options, "multi-recipe/1", &union)
        .unwrap_err()
        .to_string();
    assert!(error.contains("联合目录超过64"), "{error}");
    assert_eq!(reopened.get_version(&id), Some(first.imported.version));
    assert_eq!(reopened.cook_artifact_cache_stats().producer_calls, 0);
    assert_eq!(
        fs::read(dir.path().join(".xor/import-metadata.json")).unwrap(),
        metadata
    );
    let duplicate = request(vec![coverage(0); MAX_TEXTURE_ROLES_PER_SOURCE]);
    let subset = reopened
        .cook_or_reuse_texture_roles_as(id, &path, &options, "multi-recipe/1", &duplicate)
        .unwrap();
    assert_eq!(subset.roles.len(), 1);
    assert_eq!(
        subset.roles[0].data,
        first
            .roles
            .iter()
            .find(|r| r.recipe == coverage(0))
            .unwrap()
            .data
    );
    assert_eq!(reopened.cook_artifact_cache_stats().producer_calls, 0);
}
