//! 无GPU的真实三槽布局、零活层成本与联合账本退款合同。
use super::super::{MaterialBindingKey, MaterialParameters};
use super::*;
use crate::{
    canvas_wgpu::{resource_budget::ResourceBudget, scene::mesh::SceneBatch},
    production::{RenderMaterialSurface, ResolvedRenderMaterial},
};
fn batch(factor: f32) -> SceneBatch {
    let mut material = ResolvedRenderMaterial::inline(
        "coat",
        RenderMaterialSurface {
            clearcoat: Some(xor_asset::ClearcoatParameters {
                factor,
                roughness: 0.2,
                normal_scale: -2.,
            }),
            ..Default::default()
        },
    );
    material.textures.clearcoat = Some(xor_asset::MaterialClearcoatTextures {
        normal: Some("coat-normal".into()),
        ..Default::default()
    });
    SceneBatch {
        primitive: Default::default(),
        terrain_patch_bounds: None,
        wind_recipe: None,
        volume_transform: None,
        draw_domain: Default::default(),
        indices: 0..3,
        edge_indices: 0..0,
        owner_edge_depth: false,
        instances: 0..1,
        material_key: MaterialBindingKey::new(&material, true),
        material,
        casts_shadow: false,
        hlod_proxy: false,
        mirrored: false,
        double_sided: false,
        always_shaded: false,
    }
}
#[test]
fn clearcoat_real_abi_active_or_and_128b_budget_are_atomic_and_alias_once() {
    let a = batch(0.0);
    let b = batch(1.0);
    assert_eq!(std::mem::size_of::<MaterialParameters>(), 224);
    assert_eq!(
        MaterialParameters::from(&b.material).coat,
        [1.0, 0.2, -2., 1.]
    );
    assert_eq!(
        a.material_key.clone().with_coating(true, false),
        b.material_key,
        "混Storage标量共享同资源族，活跃层由batch OR决定"
    );
    let (budget, seed) = ResourceBudget::with_initial(175, 0);
    drop(seed);
    let off = CoatBindingPlan::plan(None, &[a], &budget, None).unwrap();
    assert!(off.layout().is_empty());
    assert_eq!(budget.used_bytes(), 0);
    drop(off);
    assert!(CoatBindingPlan::plan(None, std::slice::from_ref(&b), &budget, None).is_err());
    assert_eq!(budget.used_bytes(), 0);
    let (budget, seed) = ResourceBudget::with_initial(176, 0);
    drop(seed);
    let plan = CoatBindingPlan::plan(None, &[batch(1.0), b], &budget, None).unwrap();
    assert_eq!(plan.layout().len(), 1);
    assert_eq!(budget.used_bytes(), 176);
    assert_eq!(plan.layout()[0][6], 0);
    assert_eq!(plan.layout()[0][7], 0);
    assert_eq!(plan.layout()[0][8], 1.0_f32.to_bits());
    drop(plan);
    assert_eq!(budget.used_bytes(), 0);
}
