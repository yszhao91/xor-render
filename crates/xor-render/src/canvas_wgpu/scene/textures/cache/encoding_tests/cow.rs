//! 派生摘要/格式变更与全存活预算合并合同。
use super::*;
#[test]
fn encoded_digest_and_format_invalidate_but_old_block_owner_cannot_refund_early() {
    let mut assets = native_snapshot();
    let profile = TextureDeviceProfile::for_test(limits(), true);
    let policies = TexturePolicies {
        residency: MaterialTextureResidencyPolicy::Full,
        encoding: MaterialTextureEncodingPolicy::RequireBc7,
        normal_statistics: false,
    };
    let (revision, _, _) = source::select_source(&assets.textures[0], &profile, 256, policies)
        .unwrap()
        .unwrap();
    let revisions = HashMap::from([("encoded", revision)]);
    let (budget, _bank) = ResourceBudget::with_initial(491, 268);
    let owner = budget.reserve(112).unwrap().lease(112).unwrap();
    let reader = owner.clone();
    let base = || TexturePlanBase {
        mode: TexturePlanMode::Normal,
        fallback_needed: false,
    };
    let stable = TextureUpdatePlan::new_with_profile(
        &revisions,
        &assets,
        &profile,
        256,
        base(),
        &budget,
        policies,
    )
    .unwrap();
    assert!(stable.actions.is_empty());
    drop(stable);
    let chain = Arc::make_mut(assets.textures[0].cooked_bc7.as_mut().unwrap());
    Arc::make_mut(&mut chain.mips[0].blocks)[15] ^= 1;
    chain.encoded_payload_digest = xor_asset::encoded_payload_digest(&chain.mips).unwrap();
    assert!(matches!(
        TextureUpdatePlan::new_with_profile(
            &revisions,
            &assets,
            &profile,
            256,
            base(),
            &budget,
            policies
        ),
        Err(CanvasRenderError::GpuResourceBudgetExceeded {
            requested_bytes: 112,
            reserved_bytes: 380,
            max_bytes: 491,
            ..
        })
    ));
    drop(owner);
    assert_eq!(budget.used_bytes(), 380);
    drop(reader);
    let changed = TextureUpdatePlan::new_with_profile(
        &revisions,
        &assets,
        &profile,
        256,
        base(),
        &budget,
        policies,
    )
    .unwrap();
    assert_eq!(changed.actions.len(), 1);
    assert_ne!(
        changed.residency_directory()[0].derived_payload_digest,
        revision.derived_payload_digest
    );
    assert_eq!(budget.used_bytes(), 380);
    drop(changed);
    assert_eq!(budget.used_bytes(), 268);
}
