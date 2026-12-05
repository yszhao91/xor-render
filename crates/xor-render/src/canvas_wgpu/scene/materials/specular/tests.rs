//! 两槽cold Uniform纯准入合同，资源alias按数据owner、不按材质名字重复收费。
use super::super::{MaterialBindingKey, MaterialParameters};
use super::*;
use crate::{
    canvas_wgpu::{resource_budget::ResourceBudget, scene::mesh::SceneBatch},
    production::{RenderMaterialSurface, ResolvedRenderMaterial},
};
fn batch(color: bool) -> SceneBatch {
    let mut material = ResolvedRenderMaterial::inline(
        "specular",
        RenderMaterialSurface {
            ior: Some(1.33),
            ..Default::default()
        },
    );
    material.textures.specular = Some(xor_asset::MaterialSpecularTextures {
        factor: Some("factor-linear".into()),
        color: color.then(|| "color-srgb".into()),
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
fn e77_specular_two_slot_layout_and_joint_budget_are_atomic() {
    let b = batch(true);
    assert_eq!(
        MaterialParameters::from(&b.material).optics,
        [1.33, 1., 0., 0.]
    );
    let (budget, seed) = ResourceBudget::with_initial(127, 0);
    drop(seed);
    assert!(SpecBindingPlan::plan(None, std::slice::from_ref(&b), &budget, None).is_err());
    assert_eq!(budget.used_bytes(), 0);
    let (budget, seed) = ResourceBudget::with_initial(128, 0);
    drop(seed);
    let plan = SpecBindingPlan::plan(None, &[batch(true), b], &budget, None).unwrap();
    assert_eq!(plan.layout().len(), 1);
    assert_eq!(budget.used_bytes(), 128);
    let row = plan.layout()[0];
    assert_eq!(&row[..4], &[1.0_f32.to_bits(); 4]);
    assert_eq!(&row[20..24], &[1, 1, 0, 0]);
    assert_eq!(
        &row[24..],
        &[8, 8, 1, 0, 8, 8, 1, 0],
        "请求的双图尚未驻留，实际两槽是8×8单层checker，不能伪造作者域"
    );
    assert_eq!(row[4], 1.0_f32.to_bits());
    assert_eq!(row[9], 1.0_f32.to_bits());
    assert_eq!(row[12], 1.0_f32.to_bits());
    assert_eq!(row[17], 1.0_f32.to_bits());
    assert!(SpecBindingPlan::plan(None, &[batch(false)], &budget, None).is_err());
    assert_eq!(budget.used_bytes(), 128);
    drop(plan);
    assert_eq!(budget.used_bytes(), 0);
    let mut off = batch(true);
    off.material.textures.specular = None;
    off.material_key = MaterialBindingKey::new(&off.material, true);
    let plan = SpecBindingPlan::plan(None, &[off], &budget, None).unwrap();
    assert!(plan.layout().is_empty());
    assert_eq!(budget.used_bytes(), 0);
}
