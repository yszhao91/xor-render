//! 只测纯视口事务；不拿CPUtoken安装当作GPU历史已写。
use super::state::*;
use crate::canvas::{PhysicalCanvasRect, RenderCanvasProfile, RenderCanvasRequest};

fn request(id: &str) -> RenderCanvasRequest {
    RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        id: id.into(),
        rect: PhysicalCanvasRect::new(0, 0, 64, 64),
        profile: RenderCanvasProfile::Scene3D,
        clear_color: [0.0; 4],
        view_camera: None,
    }
}

#[test]
fn reorder_preserves_logical_history_slots_and_unique_tokens() {
    let mut registry = LodViewHistory::default();
    let first = registry
        .plan(&[request("a"), request("b")], false, u32::MAX)
        .unwrap();
    let a = first.for_view(0);
    let b = first.for_view(1);
    assert_ne!(a.slot, b.slot);
    assert_ne!(a.token, b.token);
    registry.commit(first);
    let second = registry
        .plan(&[request("b"), request("a")], false, u32::MAX)
        .unwrap();
    assert_eq!(second.for_view(0), b);
    assert_eq!(second.for_view(1), a);
}

#[test]
fn invalid_ids_force_base_without_remapping_the_independent_view() {
    let mut registry = LodViewHistory::default();
    let first = registry.plan(&[request("keep")], false, u32::MAX).unwrap();
    let keep = first.for_view(0);
    registry.commit(first);
    let mixed = registry
        .plan(
            &[request(""), request("dup"), request("dup"), request("keep")],
            false,
            u32::MAX,
        )
        .unwrap();
    for slot in 0..3 {
        assert_eq!(mixed.for_view(slot).words(), [0; 4]);
    }
    assert_eq!(mixed.for_view(3), keep);
    assert_eq!(mixed.entries.iter().flatten().count(), 1);
}

#[test]
fn renamed_profile_and_missing_then_returned_view_cannot_borrow_history() {
    let mut registry = LodViewHistory::default();
    let first = registry.plan(&[request("a")], false, u32::MAX).unwrap();
    let old = first.for_view(0);
    registry.commit(first);
    let renamed = registry.plan(&[request("b")], false, u32::MAX).unwrap();
    assert_ne!(renamed.for_view(0).token, old.token);
    let mut changed = request("a");
    changed.profile = RenderCanvasProfile::Game;
    let profile = registry.plan(&[changed], false, u32::MAX).unwrap();
    assert_ne!(profile.for_view(0).token, old.token);
    registry.commit(registry.plan(&[], false, u32::MAX).unwrap());
    assert!(registry.entries.iter().all(Option::is_none));
    assert_ne!(
        registry
            .plan(&[request("a")], false, u32::MAX)
            .unwrap()
            .for_view(0)
            .token,
        old.token
    );
}

#[test]
fn catalog_replacement_colds_all_views_without_recycling_tokens() {
    let mut registry = LodViewHistory::default();
    let first = registry
        .plan(&[request("a"), request("b")], false, u32::MAX)
        .unwrap();
    let old = first.for_view(0);
    registry.commit(first);
    let replacement = registry
        .plan(&[request("a"), request("b")], true, u32::MAX)
        .unwrap();
    assert!(replacement.for_view(0).token > old.token);
    assert_eq!(replacement.entries.iter().flatten().count(), 2);
}

#[test]
fn rejected_or_dropped_plan_does_not_burn_tokens_or_install_entries() {
    let registry = LodViewHistory::default();
    let accepted = registry.plan(&[request("a")], false, u32::MAX).unwrap();
    let token = accepted.for_view(0);
    drop(accepted);
    assert_eq!(registry.next_token, 0);
    assert!(registry.entries.iter().all(Option::is_none));
    assert_eq!(
        registry
            .plan(&[request("a")], false, u32::MAX)
            .unwrap()
            .for_view(0),
        token
    );
    assert!(
        registry
            .plan(&vec![request("a"); 17], false, u32::MAX)
            .is_err()
    );
    assert_eq!(registry.next_token, 0);
}

#[test]
fn exhaustion_preserves_current_identity_and_rejects_new_or_rebuilt_identity() {
    let mut registry = LodViewHistory::default();
    registry.commit(registry.plan(&[request("a")], false, u32::MAX).unwrap());
    registry.next_token = u64::MAX;
    let token = registry
        .plan(&[request("a")], false, u32::MAX)
        .unwrap()
        .for_view(0);
    assert_ne!(token.token, 0);
    assert!(registry.plan(&[request("b")], false, u32::MAX).is_err());
    assert!(registry.plan(&[request("a")], true, u32::MAX).is_err());
    assert_eq!(registry.next_token, u64::MAX);
    assert_eq!(registry.entries[0].as_ref().unwrap().id.as_ref(), "a");
}

#[test]
fn cad_and_empty_requests_do_not_claim_gpu_history() {
    let registry = LodViewHistory::default();
    let mut cad = request("cad");
    cad.profile = RenderCanvasProfile::Cad;
    let plan = registry.plan(&[cad], false, u32::MAX).unwrap();
    assert_eq!(plan.for_view(0).words(), [0; 4]);
    assert_eq!(plan.next_token, 0);
    assert!(
        registry
            .plan(&[], true, u32::MAX)
            .unwrap()
            .entries
            .iter()
            .all(Option::is_none)
    );
}

#[test]
fn high_u32_token_word_is_preserved_and_token_zero_is_invalid() {
    let registry = LodViewHistory {
        next_token: u64::from(u32::MAX),
        ..Default::default()
    };
    assert_eq!(
        registry
            .plan(&[request("a")], false, u32::MAX)
            .unwrap()
            .for_view(0)
            .words(),
        [0, 0, 1, 1]
    );
    assert_eq!(HistoryViewToken::default().words(), [0; 4]);
}

#[test]
fn complete_mask_changes_identity_and_zero_has_no_sentinel_meaning() {
    let mut registry = LodViewHistory::default();
    let requests = [request("same")];
    let initial = registry.plan(&requests, false, 1).unwrap();
    let old = initial.for_view(0);
    registry.commit(initial);
    for mask in [1 << 16, 1 << 31, 0, u32::MAX] {
        let plan = registry.plan(&requests, false, mask).unwrap();
        assert_ne!(plan.for_view(0), old);
        assert_eq!(plan.entries[0].as_ref().unwrap().cull_mask, mask);
        let expected = plan.for_view(0);
        // 未提交纯计划不污染原身份；返回原mask仍是同token。
        drop(plan);
        assert_eq!(registry.plan(&requests, false, 1).unwrap().for_view(0), old);
        assert_eq!(
            registry.plan(&requests, false, mask).unwrap().for_view(0),
            expected
        );
    }
    registry.commit(registry.plan(&requests, false, 0).unwrap());
    assert_eq!(registry.entries[0].as_ref().unwrap().cull_mask, 0);
    assert_ne!(registry.plan(&requests, false, 1).unwrap().for_view(0), old);
}
