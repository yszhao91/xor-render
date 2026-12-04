//! checked账本、CAS与控制票据合同。
use super::*;

#[test]
fn exact_limit_and_one_byte_reject_without_pollution() {
    let memory = HostMemory::new(48);
    let reservation = memory.reserve(48).unwrap();
    assert_eq!(memory.limit_bytes(), 48);
    assert_eq!(
        memory.reserve(1).unwrap_err(),
        HostMemoryError::BudgetExceeded {
            requested_bytes: 1,
            reserved_bytes: 48,
            max_bytes: 48,
        }
    );
    assert_eq!(memory.used_bytes(), 48);
    drop(reservation);
    assert_eq!(memory.used_bytes(), 0);
}

#[test]
fn grow_failure_keeps_original_and_shrink_refunds_only_difference() {
    let memory = HostMemory::new(148);
    let mut reservation = memory.reserve(100).unwrap();
    assert!(reservation.grow_to(149).is_err());
    assert_eq!(reservation.bytes(), 100);
    assert_eq!(memory.used_bytes(), 100);
    reservation.grow_to(148).unwrap();
    reservation.shrink_to(48).unwrap();
    assert_eq!(memory.used_bytes(), 48);
    assert_eq!(reservation.grow_to(47), Err(HostMemoryError::InvalidResize));
    assert_eq!(
        reservation.shrink_to(49),
        Err(HostMemoryError::InvalidResize)
    );
    drop(reservation);
    assert_eq!(memory.used_bytes(), 0);
}

#[test]
fn checked_arithmetic_overflow_is_atomic() {
    let memory = HostMemory::new(u64::MAX);
    let reservation = memory.reserve(u64::MAX).unwrap();
    assert_eq!(
        memory.reserve(1).unwrap_err(),
        HostMemoryError::CapacityOverflow
    );
    assert_eq!(memory.used_bytes(), u64::MAX);
    drop(reservation);
    assert_eq!(
        HostMemory::preparation_bytes(u64::MAX, 0, 0, 0),
        Err(HostMemoryError::CapacityOverflow)
    );
    assert_eq!(
        HostMemory::preparation_bytes(0, u64::MAX, 1, 0),
        Err(HostMemoryError::CapacityOverflow)
    );
    assert_eq!(
        HostMemory::resident_bytes(u64::MAX, 0, 0),
        Err(HostMemoryError::CapacityOverflow)
    );
}

#[test]
fn frozen_work_and_resident_formulas_include_header_allowance() {
    let n = 4096 * 2048;
    let h = 2_109_440;
    assert_eq!(
        HostMemory::preparation_bytes(n, 1_107_476, h, 17),
        Ok(407_979_557)
    );
    assert_eq!(HostMemory::resident_bytes(n, h, 17), Ok(203_436_049));
}

#[test]
fn concurrent_cas_admits_only_the_limit() {
    let memory = HostMemory::new(7);
    let entered = Arc::new(Barrier::new(17));
    let completed = Arc::new(Barrier::new(17));
    let workers: Vec<_> = (0..16)
        .map(|_| {
            let memory = memory.clone();
            let entered = entered.clone();
            let completed = completed.clone();
            std::thread::spawn(move || {
                entered.wait();
                let reservation = memory.reserve(1).ok();
                completed.wait();
                reservation
            })
        })
        .collect();
    entered.wait();
    completed.wait();
    assert_eq!(memory.used_bytes(), 7);
    let reservations: Vec<_> = workers
        .into_iter()
        .filter_map(|w| w.join().unwrap())
        .collect();
    assert_eq!(reservations.len(), 7);
    drop(reservations);
    assert_eq!(memory.used_bytes(), 0);
}

#[test]
fn control_lease_clone_charges_once_until_last_owner() {
    let memory = HostMemory::new(65_536);
    let lease = memory.reserve(65_536).unwrap().into_lease();
    let clone = lease.clone();
    assert_eq!(lease.bytes(), 65_536);
    assert!(lease.same_allocation(&clone));
    drop(lease);
    assert_eq!(memory.used_bytes(), 65_536);
    drop(clone);
    assert_eq!(memory.used_bytes(), 0);
}
