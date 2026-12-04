//! 受管asset与退休任务的真实owner合同。
use super::*;

#[test]
fn asset_clone_and_metadata_share_real_storage_and_charge() {
    let memory = HostMemory::new(resident() + 100);
    let registry = OwnerRegistry::new(64);
    let first = managed(&memory, &registry);
    let clone = first.clone();
    assert!(std::ptr::eq(
        first.rgba32f().as_ptr(),
        clone.rgba32f().as_ptr()
    ));
    assert!(std::ptr::eq(
        first.rgba16f_le().as_ptr(),
        clone.rgba16f_le().as_ptr()
    ));
    assert!(std::ptr::eq(first.metadata(), clone.metadata()));
    assert!(std::ptr::eq(first.asset_key(), clone.asset_key()));
    assert_eq!(memory.used_bytes(), resident());
    drop(first);
    assert!(registry.try_retire_one().is_none());
    drop(clone);
    assert_eq!(memory.used_bytes(), resident());
    let mut task = registry.try_retire_one().unwrap();
    task.execute();
    assert_eq!(memory.used_bytes(), 0);
    assert!(registry.is_empty());
}

#[test]
fn equal_digest_new_physical_storage_is_charged_separately() {
    let memory = HostMemory::new(2 * resident() + 100);
    let registry = OwnerRegistry::new(64);
    let first = managed(&memory, &registry);
    let second = managed(&memory, &registry);
    assert_eq!(first.content_id(), second.content_id());
    assert!(!std::ptr::eq(
        first.rgba16f_le().as_ptr(),
        second.rgba16f_le().as_ptr()
    ));
    assert_eq!(memory.used_bytes(), 2 * resident());
    drop((first, second));
    for _ in 0..2 {
        let mut task = registry.try_retire_one().unwrap();
        task.execute();
    }
    assert_eq!(memory.used_bytes(), 0);
}

#[test]
fn boxed_busy_task_drop_does_not_release_pixels_or_charge() {
    let memory = HostMemory::new(resident() + 100);
    let registry = OwnerRegistry::new(64);
    drop(managed(&memory, &registry));
    let task: Box<dyn Job> = Box::new(registry.try_retire_one().unwrap());
    assert!(registry.try_retire_one().is_none());
    drop(task);
    assert_eq!(memory.used_bytes(), resident());
    assert_eq!(registry.owner_count(), Some(1));
    let mut retried = registry.try_retire_one().unwrap();
    retried.execute();
    retried.execute();
    assert_eq!(memory.used_bytes(), 0);
}

#[test]
fn reserved_slots_bound_heavy_work_and_failed_slot_can_be_reused() {
    let registry = OwnerRegistry::new(1);
    let slot = registry.try_reserve_owner().unwrap().unwrap();
    assert!(matches!(
        registry.try_reserve_owner(),
        Err(HostMemoryError::OwnerLimit)
    ));
    drop(slot);
    assert!(registry.is_empty());
    assert!(registry.try_reserve_owner().unwrap().is_some());
}

#[test]
fn close_preserves_guard_until_external_drop_then_worker_retirement() {
    let memory = HostMemory::new(resident() + 100);
    let registry = OwnerRegistry::new(64);
    let asset = managed(&memory, &registry);
    registry.close();
    assert!(matches!(
        registry.try_reserve_owner(),
        Err(HostMemoryError::RegistryClosed)
    ));
    assert!(registry.try_retire_one().is_none());
    assert!(!registry.is_empty());
    drop(asset);
    let mut task = registry.try_retire_one().unwrap();
    task.execute();
    assert!(registry.is_empty());
    assert_eq!(memory.used_bytes(), 0);
}

#[test]
fn unmanaged_constructor_and_double_attach_boundary_are_explicit() {
    assert!(!asset().host_is_managed());
    let memory = HostMemory::new(2 * resident() + 100);
    let registry = OwnerRegistry::new(64);
    let asset = managed(&memory, &registry);
    let slot = registry.try_reserve_owner().unwrap().unwrap();
    assert!(matches!(
        slot.finish(
            asset.clone(),
            memory.reserve(resident() + 100).unwrap(),
            resident()
        ),
        Err(HostMemoryError::AlreadyManaged)
    ));
    assert_eq!(memory.used_bytes(), resident());
    drop(asset);
    let mut task = registry.try_retire_one().unwrap();
    task.execute();
    assert_eq!(memory.used_bytes(), 0);
}

#[test]
fn retirement_statistics_count_only_sole_guard_and_real_task() {
    let memory = HostMemory::new(resident() + 100);
    let registry = OwnerRegistry::new(64);
    let asset = managed(&memory, &registry);
    assert_eq!(registry.try_stats().unwrap().ready_to_retire_bytes, 0);
    drop(asset);
    assert_eq!(
        registry.try_stats().unwrap().ready_to_retire_bytes,
        resident()
    );
    let mut task = registry.try_retire_one().unwrap();
    assert_eq!(registry.try_stats().unwrap().retiring_bytes, resident());
    let worker = std::thread::spawn(move || task.execute());
    worker.join().unwrap();
    let stats = registry.try_stats().unwrap();
    assert_eq!(stats.owner_count, 0);
    assert_eq!(stats.retiring_bytes, 0);
    assert_eq!(memory.used_bytes(), 0);
}

#[test]
fn repeated_small_owner_retirement_reuses_bounded_registry() {
    let memory = HostMemory::new(resident() + 100);
    let registry = OwnerRegistry::new(1);
    for _ in 0..1000 {
        drop(managed(&memory, &registry));
        let mut task = registry.try_retire_one().unwrap();
        task.execute();
        assert!(registry.is_empty());
        assert_eq!(memory.used_bytes(), 0);
    }
}
