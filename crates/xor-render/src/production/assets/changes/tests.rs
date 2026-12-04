//! 合并检查窄纹理分类、所有结构描述保守Full和待提交完整更新的粘性。
use super::*;
use crate::production::*;
use std::sync::Arc;
#[path = "description_tests.rs"]
mod description_tests;
#[path = "named_tests.rs"]
mod named_tests;

fn input() -> RenderAssetSnapshot {
    RenderAssetSnapshot {
        textures: vec![RenderTextureAsset {
            key: "image".into(),
            revision: 1,
            srgb: false,
            mip_provenance: None,
            cooked_bc7: None,
            mips: vec![RenderTextureMip {
                width: 1,
                height: 1,
                rgba8: Arc::from([1u8, 2, 3, 255]),
            }],
        }],
        meshes: vec![RenderMeshAsset {
            animation: None,
            key: "mesh".into(),
            revision: 1,
            vertices: Arc::from([]),
            indices: Arc::from([]),
            uv1: None,
            submeshes: vec![RenderSubmesh {
                primitive: Default::default(),
                volume_transform: None,
                index_start: 0,
                index_count: 3,
                material_slot: 0,
                uv1_available: false,
                tangent_tex_coord: 0,
                default_material: Some("material".into()),
                edge_indices: Some(Arc::from([0u32, 1])),
            }],
        }],
        materials: vec![RenderMaterialAsset {
            named_parameters: Default::default(),
            program: None,
            key: "material".into(),
            revision: 1,
            label: "材质".into(),
            surface: Default::default(),
            textures: RenderMaterialTextures {
                base_color: Some("image".into()),
                ..Default::default()
            },
        }],
        material_instances: vec![RenderMaterialInstanceAsset {
            key: "instance".into(),
            revision: 1,
            label: "实例".into(),
            parent: "material".into(),
            overrides: Default::default(),
        }],
        mesh_lods: vec![RenderMeshLodChain {
            base_mesh_key: "mesh".into(),
            base_revision: 1,
            revision: 1,
            levels: vec![RenderMeshLodLevel {
                mesh_key: "coarse".into(),
                revision: 1,
                geometric_error_local: 0.1,
            }],
        }],
        ..Default::default()
    }
}

#[test]
fn texture_revisions_classify_shared_payloads_without_scene_rebuild() {
    let old = input();
    assert!(RenderAssetChanges::between(&old, &old.clone()).is_empty());
    let mut next = old.clone();
    next.textures[0].revision += 1;
    next.textures[0].mips[0].rgba8 = Arc::from([7u8, 8, 9, 255]);
    let changes = RenderAssetChanges::between(&old, &next);
    assert!(!changes.scene && changes.textures && !changes.environments);
    // 新owner即使内容相同也只能按身份判断；不扫描或哈希作者字节来推测等价。
    next.textures[0].revision = old.textures[0].revision;
    next.textures[0].mips[0].rgba8 = Arc::from([1u8, 2, 3, 255]);
    assert!(RenderAssetChanges::between(&old, &next).textures);
    next = old.clone();
    next.textures.clear();
    assert_eq!(RenderAssetChanges::between(&old, &next), changes);
}

#[test]
fn texture_revision_scene_descriptors_preserve_full_and_author_float_bits() {
    let old = input();
    let check = |next: RenderAssetSnapshot| {
        let changes = RenderAssetChanges::between(&old, &next);
        assert!(
            changes.scene && !changes.textures,
            "实际结构或材质描述变化必须Full"
        );
    };
    let mut next = old.clone();
    next.materials[0].surface.alpha_mode = RenderAlphaMode::Mask;
    check(next);
    let mut next = old.clone();
    next.materials[0].textures.coordinates.normal = Some(TextureUvTransform {
        tex_coord: 1,
        ..Default::default()
    });
    check(next);
    let mut next = old.clone();
    next.material_instances[0]
        .overrides
        .textures
        .coordinates
        .normal = Some(Default::default());
    check(next); // None继承不等同显式UV0重置。
    let mut next = old.clone();
    next.materials[0].surface.metallic = -0.0;
    check(next);
    let mut next = old.clone();
    next.meshes[0].submeshes[0].edge_indices = Some(Arc::from([0u32, 1]));
    check(next); // 相同边线内容的新owner也保守Full，不能隐式逐index比较。
    let mut next = old.clone();
    next.meshes[0].submeshes[0].primitive =
        RenderPrimitiveBinding::SurfaceContours { side_mask: 1 };
    check(next.clone());
    let mut new_mask = next.clone();
    new_mask.meshes[0].submeshes[0].primitive =
        RenderPrimitiveBinding::SurfaceContours { side_mask: 2 };
    assert!(RenderAssetChanges::between(&next, &new_mask).requires_scene_rebuild());
    let mut next = old.clone();
    next.meshes[0].submeshes[0].tangent_tex_coord = 1;
    check(next);
    let mut next = old.clone();
    next.meshes[0].submeshes[0].volume_transform =
        Some(xor_asset::ModelVolumeTransform::identity());
    check(next.clone()); // None不是已捕获I，同revision真实度量变化仍必须发布。
    let mut changed = next.clone();
    changed.meshes[0].submeshes[0]
        .volume_transform
        .as_mut()
        .unwrap()
        .baked_from_mesh[2][2] = 3.;
    assert!(RenderAssetChanges::between(&next, &changed).scene);
    assert!(RenderAssetChanges::between(&changed, &changed.clone()).is_empty());
    let mut next = old.clone();
    next.mesh_lods[0].levels[0].geometric_error_local = 0.2;
    check(next);
}

#[test]
fn texture_revision_dirty_flags_keep_pending_full_until_real_commit() {
    let old = input();
    let mut texture = old.clone();
    texture.textures[0].revision += 1;
    let mut structure = old.clone();
    structure.materials[0].surface.double_sided = true;
    let (mut full, mut narrow) = (false, false);
    RenderAssetChanges::between(&old, &structure).mark_pending(&mut full, &mut narrow);
    RenderAssetChanges::between(&old, &texture).mark_pending(&mut full, &mut narrow);
    RenderAssetChanges::between(&old, &old).mark_pending(&mut full, &mut narrow);
    assert!(full && narrow, "新纹理不能把之前尚未提交的Full覆盖掉");
    // 初次构造已有Full；发布只有纹理也不能把冷初始化降成窄事务。
    let (mut cold, mut textures) = (true, false);
    RenderAssetChanges::between(&old, &texture).mark_pending(&mut cold, &mut textures);
    assert!(cold && textures);
}
