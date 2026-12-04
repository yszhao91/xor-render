use super::super::{budget::admit, lifetime::CookCompletionToken};
use crate::canvas_wgpu::resource_budget::ResourceBudget;

#[test]
fn cancellation_and_observer_drop_never_publish_ready() {
    let token = CookCompletionToken::default();
    let observer = token.clone();
    let pending_callback = {
        let token = token.clone();
        move || token.completed()
    };
    drop(pending_callback);
    assert!(!token.is_ready());
    drop(observer);
    assert!(!token.is_ready());
    token.completed();
    assert!(token.is_ready());
}

#[test]
fn lease_observers_charge_once_and_account_observers_cannot_keep_allocation_alive() {
    let budget = ResourceBudget::with_initial(128, 0).0;
    let observer = budget.clone();
    let mut tickets = admit(&budget, &[64, 64]).unwrap();
    let earlier_host = tickets.remove(0);
    let submitted_prefix = tickets.remove(0);
    let duplicate = earlier_host.clone();
    assert!(duplicate.same_allocation(&earlier_host));
    assert!(!duplicate.same_allocation(&submitted_prefix));
    assert_eq!(observer.used_bytes(), 128);
    drop(submitted_prefix);
    assert_eq!(observer.used_bytes(), 64);
    assert!(admit(&budget, &[65]).is_err());
    drop(earlier_host);
    assert_eq!(observer.used_bytes(), 64);
    drop(duplicate);
    assert_eq!(observer.used_bytes(), 0);
    drop(budget);
    assert_eq!(observer.used_bytes(), 0);
}

#[test]
fn different_budget_domains_never_deduplicate_by_local_identifier() {
    let first = ResourceBudget::with_initial(64, 0).0;
    let second = ResourceBudget::with_initial(64, 0).0;
    let a = admit(&first, &[64]).unwrap().remove(0);
    let b = admit(&second, &[64]).unwrap().remove(0);
    assert_eq!(a.id(), b.id());
    assert!(!a.same_allocation(&b));
    assert_eq!(first.used_bytes() + second.used_bytes(), 128);
}
