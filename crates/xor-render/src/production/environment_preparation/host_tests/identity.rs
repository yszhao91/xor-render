//! 小头配置不得掩盖业务key实际容量。
use super::*;

#[test]
fn tiny_header_does_not_hide_eight_kib_identity_and_one_byte_rejects() {
    let key = EnvironmentAssetKey {
        namespace: "n".repeat(4096),
        key: "k".repeat(4096),
    };
    let k = HostMemory::identity_bytes(&key).unwrap();
    assert!(k > 8192);
    let h = 4096;
    let p = HostMemory::preparation_bytes(2, 0, h, k).unwrap();
    let memory = HostMemory::new(p - 1);
    let mut reservation = memory.reserve(h).unwrap();
    assert!(matches!(
        reservation.grow_to(p),
        Err(HostMemoryError::BudgetExceeded { .. })
    ));
    assert_eq!(memory.used_bytes(), h);
    assert_eq!(HostMemory::resident_bytes(2, h, k).unwrap(), 48 + h + k);
}
