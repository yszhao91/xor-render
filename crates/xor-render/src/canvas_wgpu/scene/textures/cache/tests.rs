use super::test_fixtures::full_revision;
use super::*;
use crate::canvas_wgpu::{CanvasRenderError, resource_budget::ResourceBudget};
use crate::production::{
    MaterialTextureResidencyPolicy, RenderAssetSnapshot, RenderMaterialAsset, RenderTextureAsset,
    RenderTextureMip,
};
use std::collections::HashMap;

fn new_plan(
    revisions: &HashMap<&str, Revision>,
    assets: &RenderAssetSnapshot,
    limits: &wgpu::Limits,
    max_chunk: u64,
) -> Result<TextureUpdatePlan, CanvasRenderError> {
    let (budget, _) = ResourceBudget::with_initial(u64::MAX, 0);
    TextureUpdatePlan::new(
        revisions,
        assets,
        limits,
        max_chunk,
        TexturePlanBase {
            mode: TexturePlanMode::Normal,
            fallback_needed: false,
        },
        &budget,
        MaterialTextureResidencyPolicy::Full,
    )
}

fn limits() -> wgpu::Limits {
    wgpu::Limits {
        max_texture_dimension_2d: 1024,
        max_buffer_size: 16 * 1024 * 1024,
        ..Default::default()
    }
}

fn asset(key: &str, revision: u64, extent: [u32; 2]) -> RenderTextureAsset {
    RenderTextureAsset {
        cooked_bc7: None,
        mip_provenance: None,
        key: key.into(),
        revision,
        srgb: true,
        mips: vec![RenderTextureMip {
            width: extent[0],
            height: extent[1],
            rgba8: vec![0; (extent[0] * extent[1] * 4) as usize].into(),
        }],
    }
}

fn snapshot(textures: Vec<RenderTextureAsset>) -> RenderAssetSnapshot {
    RenderAssetSnapshot {
        textures,
        ..Default::default()
    }
}

#[test]
fn only_last_source_positions_generate_upload_actions_and_budget() {
    let assets = snapshot(vec![
        asset("a", 1, [257, 257]),
        asset("b", 1, [1, 1]),
        asset("a", 2, [37, 19]),
        asset("c", 1, [2, 2]),
        asset("b", 2, [3, 1]),
    ]);
    let plan = new_plan(&HashMap::new(), &assets, &limits(), 16 * 1024 * 1024).unwrap();
    let final_only = snapshot(vec![
        assets.textures[2].clone(),
        assets.textures[3].clone(),
        assets.textures[4].clone(),
    ]);
    let reference = new_plan(&HashMap::new(), &final_only, &limits(), 16 * 1024 * 1024).unwrap();
    let indices = plan
        .actions
        .iter()
        .map(|action| match action {
            TextureAction::Upload { index, .. } => *index,
            TextureAction::Remove(_)
            | TextureAction::Promote { .. }
            | TextureAction::Alias { .. } => {
                panic!("合法的最终Full版本只生成上传")
            }
        })
        .collect::<Vec<_>>();
    assert_eq!(indices, [2, 3, 4]);
    assert_eq!(plan.staging_bytes, reference.staging_bytes);
    assert_eq!(plan.live.len(), 3);
    assert_eq!(plan.rejected, 0);
    assert!(
        plan.staging_bytes < 131072,
        "废弃的大图不能阻止128KiB暂存准入"
    );
}

#[test]
fn every_invalid_item_is_counted_but_only_final_validity_changes_cache() {
    let mut invalid_a = asset("a", 1, [2, 2]);
    invalid_a.mips[0].rgba8 = vec![0; 4].into();
    let mut invalid_b = asset("b", 2, [1, 1]);
    invalid_b.mips.push(invalid_b.mips[0].clone());
    let assets = snapshot(vec![
        invalid_a,
        asset("a", 2, [1, 1]),
        asset("b", 1, [257, 257]),
        invalid_b,
    ]);
    let plan = new_plan(&HashMap::new(), &assets, &limits(), 16 * 1024 * 1024).unwrap();
    assert_eq!(plan.rejected, 2);
    assert_eq!(plan.actions.len(), 2);
    assert!(matches!(
        plan.actions[0],
        TextureAction::Upload { index: 1, .. }
    ));
    assert!(matches!(&plan.actions[1], TextureAction::Remove(key) if key == "b"));
    let reference = MipUploadPlan::new([1, 1], 0, 4, &limits(), 16 * 1024 * 1024).unwrap();
    assert_eq!(plan.staging_bytes, reference.staging_bytes);
}

#[test]
fn discarded_device_invalid_versions_keep_diagnostics_without_mip_capacity() {
    let assets = snapshot(vec![asset("a", 1, [257, 1]), asset("a", 2, [1, 1])]);
    let small_device = wgpu::Limits {
        max_texture_dimension_2d: 128,
        max_buffer_size: 1024,
        ..limits()
    };
    let plan = new_plan(&HashMap::new(), &assets, &small_device, 1024).unwrap();
    assert_eq!(plan.rejected, 1);
    assert_eq!(plan.actions.len(), 1);
    assert!(matches!(
        plan.actions[0],
        TextureAction::Upload { index: 1, .. }
    ));
    let small_row = wgpu::Limits {
        max_buffer_size: 1024,
        ..limits()
    };
    let row_plan = new_plan(&HashMap::new(), &assets, &small_row, 1024).unwrap();
    assert_eq!(row_plan.rejected, 1, "源行1028B的padding不符合1024B块");
    assert_eq!(row_plan.staging_bytes, plan.staging_bytes);
}

#[test]
fn existing_final_revision_survives_obsolete_versions_and_material_only_changes() {
    let mut bad = asset("paint", 0, [1, 1]);
    bad.mips.clear();
    let mut assets = snapshot(vec![
        asset("paint", 1, [257, 257]),
        bad,
        asset("paint", 2, [37, 19]),
    ]);
    let revisions = HashMap::from([("paint", full_revision(2, true, [37, 19], 1))]);
    for revision in 1..=2 {
        assets.materials = vec![RenderMaterialAsset {
            named_parameters: Default::default(),
            program: None,
            key: "named".into(),
            revision,
            label: format!("材质修订{revision}"),
            surface: Default::default(),
            textures: Default::default(),
        }];
        let plan = new_plan(&revisions, &assets, &limits(), 16 * 1024 * 1024).unwrap();
        assert!(
            plan.actions.is_empty(),
            "已缓存的最终版本不能被废弃版本扰动"
        );
        assert_eq!(plan.staging_bytes, 0);
        assert_eq!(plan.rejected, 1);
    }
    assets.textures[2].srgb = false;
    let changed = new_plan(&revisions, &assets, &limits(), 16 * 1024 * 1024).unwrap();
    assert!(matches!(
        changed.actions[0],
        TextureAction::Upload { index: 2, .. }
    ));
}

#[test]
fn final_invalid_version_removes_cached_key_without_obsolete_upload() {
    let assets = snapshot(vec![
        asset("paint", 1, [257, 257]),
        RenderTextureAsset {
            cooked_bc7: None,
            mip_provenance: None,
            key: "paint".into(),
            revision: 2,
            srgb: true,
            mips: Vec::new(),
        },
    ]);
    let revisions = HashMap::from([("paint", full_revision(1, true, [257, 257], 1))]);
    let plan = new_plan(&revisions, &assets, &limits(), 16 * 1024 * 1024).unwrap();
    assert_eq!(plan.rejected, 1);
    assert_eq!(plan.staging_bytes, 0);
    assert_eq!(plan.actions.len(), 1);
    assert!(matches!(&plan.actions[0], TextureAction::Remove(key) if key == "paint"));
}
