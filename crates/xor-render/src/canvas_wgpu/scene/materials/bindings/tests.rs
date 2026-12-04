//! CPU 只验证真实容量凭证与五槽解析合同，不声称 GPU 图像或提交完成。

use super::{resolve_slots, unique_leases};
use crate::{
    canvas_wgpu::{
        resource_budget::{ResourceBudget, ResourceLease},
        scene::textures::TextureFallback,
    },
    production::RenderMaterialTextures,
};

fn bank() -> (ResourceBudget, [ResourceLease; 4]) {
    let (budget, seed) = ResourceBudget::with_initial(1024, 0);
    drop(seed);
    let mut reservation = budget.reserve(268).unwrap();
    let leases = [4, 4, 4, 256].map(|bytes| reservation.lease(bytes).unwrap());
    assert_eq!(reservation.remaining_bytes(), 0);
    (budget, leases)
}

fn fallback(bank: &[ResourceLease; 4], fallback: TextureFallback) -> &ResourceLease {
    match fallback {
        TextureFallback::WhiteSrgb => &bank[0],
        TextureFallback::WhiteLinear => &bank[1],
        TextureFallback::FlatNormal => &bank[2],
    }
}

#[test]
fn absent_five_slots_share_three_allocations_and_bank_retains_unused_checker() {
    let (budget, bank) = bank();
    let slots = resolve_slots(&RenderMaterialTextures::default(), |key, kind| {
        assert!(key.is_none());
        fallback(&bank, kind)
    });
    let dependencies = unique_leases(slots.into_iter());
    assert_eq!(dependencies.len(), 3);
    assert_eq!(
        dependencies.iter().map(ResourceLease::bytes).sum::<u64>(),
        12
    );
    assert_eq!(budget.used_bytes(), 268);
    assert_eq!(bank[3].reference_count(), 1);
    let expected_order = [&bank[0], &bank[2], &bank[1]];
    assert!(
        dependencies
            .iter()
            .zip(expected_order)
            .all(|(dep, slot)| dep.same_allocation(slot))
    );
    drop(dependencies);
    assert_eq!(
        budget.used_bytes(),
        268,
        "默认纹理组不会因一个材质消失而提前退款"
    );
    drop(bank);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn named_slots_reach_resolver_and_aliases_survive_bank_and_asset_owners() {
    let (budget, bank) = bank();
    let mut reservation = budget.reserve(72).unwrap();
    let asset = reservation.lease(72).unwrap();
    let textures = RenderMaterialTextures {
        anisotropy: None,
        sheen: None,
        transmission: None,
        volume: None,
        specular: None,

        coordinates: Default::default(),
        samplers: Default::default(),
        base_color: Some("共享资产".into()),
        normal: Some("缺失法线".into()),
        metallic_roughness: None,
        occlusion: Some("共享资产".into()),
        emissive: Some("另一个缺失名".into()),
        clearcoat: None,
    };
    let mut named_requests = Vec::new();
    let slots = resolve_slots(&textures, |key, kind| match key {
        Some(key) => {
            named_requests.push(key.to_owned());
            if key == "共享资产" {
                &asset
            } else {
                &bank[3]
            }
        }
        None => fallback(&bank, kind),
    });
    assert_eq!(
        named_requests,
        ["共享资产", "缺失法线", "共享资产", "另一个缺失名"]
    );
    let dependencies = unique_leases(slots.into_iter());
    assert_eq!(dependencies.len(), 3);
    assert!(dependencies[0].same_allocation(&asset));
    assert!(dependencies[1].same_allocation(&bank[3]));
    assert!(dependencies[2].same_allocation(&bank[1]));
    drop(asset);
    drop(bank);
    assert_eq!(budget.used_bytes(), 72 + 256 + 4);
    drop(dependencies);
    assert_eq!(budget.used_bytes(), 0, "绑定最后一个别名归还后才退款");
}

#[test]
fn same_numeric_id_across_domains_and_different_asset_allocations_do_not_alias() {
    let (first, first_seed) = ResourceBudget::with_initial(100, 0);
    let (second, second_seed) = ResourceBudget::with_initial(100, 0);
    drop((first_seed, second_seed));
    let mut first_reservation = first.reserve(48).unwrap();
    let mut second_reservation = second.reserve(24).unwrap();
    let a = first_reservation.lease(24).unwrap();
    let b = second_reservation.lease(24).unwrap();
    let different_asset = first_reservation.lease(24).unwrap();
    assert_eq!(a.id(), b.id());
    let dependencies = unique_leases([&a, &b, &a, &different_asset, &b].into_iter());
    assert_eq!(dependencies.len(), 3);
    assert!(dependencies[0].same_allocation(&a));
    assert!(dependencies[1].same_allocation(&b));
    assert!(dependencies[2].same_allocation(&different_asset));
    drop((a, b, different_asset));
    assert_eq!((first.used_bytes(), second.used_bytes()), (48, 24));
    drop(dependencies);
    assert_eq!((first.used_bytes(), second.used_bytes()), (0, 0));
}

#[test]
fn shared_old_binding_dependencies_preserve_charge_during_revision_replacement() {
    let (budget, seed) = ResourceBudget::with_initial(128, 0);
    drop(seed);
    let mut reservation = budget.reserve(64).unwrap();
    let old_texture = reservation.lease(64).unwrap();
    let old_dependencies = unique_leases([&old_texture; 5].into_iter());
    assert_eq!(old_dependencies.len(), 1);
    let old_reader = old_dependencies.clone();
    drop(old_texture);
    let mut new_reservation = budget.reserve(64).unwrap();
    let new_texture = new_reservation.lease(64).unwrap();
    let new_dependencies = unique_leases([&new_texture; 5].into_iter());
    assert!(!old_dependencies[0].same_allocation(&new_dependencies[0]));
    drop(old_dependencies);
    assert_eq!(budget.used_bytes(), 128, "重绑不删除旧读者的实际分配费用");
    drop(old_reader);
    assert_eq!(budget.used_bytes(), 64);
    drop((new_texture, new_dependencies));
    assert_eq!(budget.used_bytes(), 0);
}
