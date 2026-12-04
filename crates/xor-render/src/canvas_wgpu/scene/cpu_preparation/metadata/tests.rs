use super::*;
use std::sync::Arc;
#[test]
fn original_ledger_exact_plus_minus_one_and_last_accepted_arc_are_charged_once() {
    // 使用生产原ResourceBudget，不构造伪SceneCpuProfile或冒充设备/RSS测试。
    let (account, seed) = ResourceBudget::with_initial(128, 16);
    let old = Arc::new(retain(&account, 48).unwrap());
    assert_eq!(old.bytes(), 48);
    let reader = old.clone();
    drop(old);
    assert_eq!(account.used_bytes(), 64);
    let candidate = retain(&account, 64).unwrap();
    assert_eq!(account.used_bytes(), 128);
    let alias = candidate.clone();
    assert_eq!(account.used_bytes(), 128);
    assert!(matches!(
        retain(&account, 1),
        Err(CanvasRenderError::SceneBufferCapacityExceeded {
            required_bytes: 129,
            max_bytes: 128,
            ..
        })
    ));
    assert_eq!(account.used_bytes(), 128, "失败不得推进原收费");
    drop(candidate);
    assert_eq!(account.used_bytes(), 128, "Clone不是新费或提前退款");
    drop(alias);
    assert_eq!(account.used_bytes(), 64);
    drop(reader);
    assert_eq!(account.used_bytes(), 16, "旧成功来源最后一个Arc退出才退租");
    drop(seed);
    assert_eq!(account.used_bytes(), 0);
}
#[test]
fn failed_candidate_does_not_replace_old_and_a_later_candidate_can_use_refunded_capacity() {
    let (account, seed) = ResourceBudget::with_initial(127, 16);
    let old = retain(&account, 48).unwrap();
    assert!(retain(&account, 64).is_err());
    assert_eq!(account.used_bytes(), 64);
    {
        let pending = retain(&account, 63).unwrap();
        assert_eq!(account.used_bytes(), 127);
        drop(pending);
    }
    assert_eq!(account.used_bytes(), 64, "取消/拒发布候选自然归还原ledger");
    let recovered = retain(&account, 63).unwrap();
    assert_eq!(recovered.bytes(), 63);
    drop(recovered);
    drop(old);
    drop(seed);
    assert_eq!(account.used_bytes(), 0);
}
