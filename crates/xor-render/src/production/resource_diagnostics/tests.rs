use super::*;
#[test]
fn budget_snapshot_keeps_zero_deficit_and_unknown_current() {
    let row = ResourceBudgetSnapshot {
        domain: ResourceBudgetDomain::FrameTargets,
        live_charged_bytes: 8,
        limit_bytes: 0,
        last_encoded_current_bytes: None,
        last_encoded_scope: EncodedCapacityScope::MainAuxiliaryShadowAndFrameUniforms,
    };
    assert_eq!(row.over_limit_bytes(), 8);
    assert_eq!(row.quota_fraction(), None);
    let decoded: ResourceBudgetSnapshot =
        serde_json::from_str(&serde_json::to_string(&row).unwrap()).unwrap();
    assert_eq!(decoded, row);
    assert_ne!(
        ResourceBudgetDomain::Visibility.as_str(),
        ResourceBudgetDomain::MeshLod.as_str()
    );
}
