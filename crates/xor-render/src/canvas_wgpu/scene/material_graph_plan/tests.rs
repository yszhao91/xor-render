//! 同源冷Mask资格与Arc热复用；不使用裸地址猜mesh或GPU资源身份。
use super::*;
use crate::{
    canvas_wgpu::scene::materials::MaterialBindingKey,
    production::{MaterialGraphTextureFormat, RenderMaterialSurface, ResolvedRenderMaterial},
};

fn batch(key: Option<&str>, alpha: RenderAlphaMode, caster: bool) -> SceneBatch {
    let mut material = ResolvedRenderMaterial::inline(
        "source",
        RenderMaterialSurface {
            alpha_mode: alpha,
            ..Default::default()
        },
    );
    material.textures.base_color = key.map(str::to_owned);
    SceneBatch {
        primitive: Default::default(),
        terrain_patch_bounds: None,
        wind_recipe: None,
        volume_transform: None,
        draw_domain: Default::default(),
        indices: 0..3,
        edge_indices: 0..2,
        owner_edge_depth: false,
        instances: 0..1,
        material_key: MaterialBindingKey::new(&material, true),
        material,
        casts_shadow: caster,
        hlod_proxy: false,
        mirrored: false,
        double_sided: false,
        always_shaded: false,
    }
}

#[test]
fn cold_mask_sources_and_semantic_graph_arcs_remain_transactional_and_constant_time() {
    let mask = mask_sources(&[
        batch(Some("base"), RenderAlphaMode::Mask, true),
        batch(Some("base"), RenderAlphaMode::Mask, true),
        batch(None, RenderAlphaMode::Mask, true),
        batch(Some("opaque"), RenderAlphaMode::Opaque, true),
        batch(Some("blend"), RenderAlphaMode::Blend, true),
        batch(Some("disabled"), RenderAlphaMode::Mask, false),
    ]);
    assert_eq!(mask.as_ref(), &[None, Some("base".into())]);
    let textures = Arc::from([MaterialGraphTexture {
        derived_payload_digest: None,
        key: "base".into(),
        source_revision: 1,
        first_source_mip: 2,
        extent: [8, 4],
        mip_count: 3,
        format: MaterialGraphTextureFormat::Rgba8UnormSrgb,
    }]);
    // 288B真实布局：五槽驻留尺度、零pad、五组identity affine与整数coord/frame。
    let mut row = [0; 72];
    row[..10].fill(1.0_f32.to_bits());
    for slot in 0..5 {
        row[12 + slot * 8] = 1.0_f32.to_bits();
        row[17 + slot * 8] = 1.0_f32.to_bits();
        row[52 + slot * 4..56 + slot * 4].copy_from_slice(&[1, 1, 1, 0]);
    }
    let sampling = Arc::from([row]);
    let seed = Arc::new(MaterialGraphLayout::default());
    let surface = Arc::default();
    let statistics = Arc::from([]);
    let coating = Arc::from([]);
    let specular = Arc::from([]);
    let current = plan_layout(
        &seed,
        &textures,
        (&sampling, &coating, &specular, &surface),
        &mask,
        &statistics,
        false,
    );
    assert!(!Arc::ptr_eq(&seed, &current));
    assert!(!seed.fallback_bank, "纯计划不能发布或改变旧语义目录");
    assert!(Arc::ptr_eq(&current.textures, &textures));
    assert!(Arc::ptr_eq(&current.sampling, &sampling));
    assert!(Arc::ptr_eq(&current.mask_sources, &mask));
    let stable = plan_layout(
        &current,
        &textures,
        (&sampling, &coating, &specular, &surface),
        &mask,
        &statistics,
        false,
    );
    assert!(Arc::ptr_eq(&stable, &current));
    let changed_mask = mask_sources(&[batch(Some("other"), RenderAlphaMode::Mask, true)]);
    assert!(!Arc::ptr_eq(
        &plan_layout(
            &current,
            &textures,
            (&sampling, &coating, &specular, &surface),
            &changed_mask,
            &statistics,
            false
        ),
        &current
    ));
    let mut changed = textures.to_vec();
    changed[0].source_revision += 1;
    let changed: Arc<[MaterialGraphTexture]> = changed.into();
    assert!(!Arc::ptr_eq(
        &plan_layout(
            &current,
            &changed,
            (&sampling, &coating, &specular, &surface),
            &mask,
            &statistics,
            false
        ),
        &current
    ));
    assert_eq!(current.textures[0].source_revision, 1);
    let mut next_row = row;
    next_row[0] = 2.0_f32.to_bits();
    let next_sampling = Arc::from([next_row]);
    assert!(!Arc::ptr_eq(
        &plan_layout(
            &current,
            &textures,
            (&next_sampling, &coating, &specular, &surface),
            &mask,
            &statistics,
            false
        ),
        &current
    ));
}
