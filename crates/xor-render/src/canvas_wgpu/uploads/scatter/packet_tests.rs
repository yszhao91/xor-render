//! 多灯完整64B行与边界地址使用实际生产包预检合同。

use super::{PacketLimits, plan};

fn limits() -> PacketLimits {
    PacketLimits {
        used: 0,
        alignment: 256,
        capacity: 65536,
        storage: 128 * 1024 * 1024,
        target_size: 65536,
        dispatch: 65535,
    }
}

fn rows() -> Vec<(usize, [u32; 16])> {
    (0..256).map(|slot| (slot * 2, [slot as u32; 16])).collect()
}

#[test]
fn complete_light_rows_have_precise_address_overhead_and_dispatch() {
    let packet = plan(&rows(), 0, limits()).unwrap();
    assert_eq!(packet.width, 16);
    assert_eq!(packet.bytes, 16 + 256 * 68);
    assert_eq!(packet.written_bytes, 256 * 64);
    assert_eq!(packet.groups, (64, 1));
}

#[test]
fn full_target_binding_and_packet_capacity_are_both_prechecked() {
    let writes = rows();
    let mut exact = limits();
    exact.used = 1;
    exact.capacity = 256 + 16 + 256 * 68;
    assert_eq!(plan(&writes, 0, exact).unwrap().offset, 256);
    let mut short = limits();
    short.capacity = 16 + 256 * 68 - 1;
    assert!(plan(&writes, 0, short).is_none());
    let mut oversized = limits();
    oversized.target_size = oversized.storage + 4;
    assert!(plan(&writes, 0, oversized).is_none());
}

#[test]
fn invalid_order_range_and_overflow_reject_without_creating_a_packet() {
    let mut writes = rows();
    writes[1].0 = writes[0].0;
    assert!(plan(&writes, 0, limits()).is_none());
    writes.reverse();
    assert!(plan(&writes, 0, limits()).is_none());
    assert!(plan(&rows(), u64::MAX - 3, limits()).is_none());
    let mut writes = rows();
    writes[255].0 = usize::MAX;
    assert!(plan(&writes, 0, limits()).is_none());
    let mut overflow = limits();
    overflow.used = u64::MAX;
    assert!(plan(&rows(), 0, overflow).is_none());
}

#[test]
fn dispatch_capacity_and_shader_word_address_are_checked() {
    let mut small = limits();
    small.dispatch = 7;
    assert!(plan(&rows(), 0, small).is_none());
    let mut exact = limits();
    exact.dispatch = 8;
    assert_eq!(plan(&rows(), 0, exact).unwrap().groups, (8, 8));
    let mut wide = limits();
    wide.target_size = u64::from(u32::MAX) * 4 + 32;
    wide.storage = wide.target_size;
    wide.capacity = 131072;
    let base = u64::from(u32::MAX) * 4 - 65536 + 16;
    let writes = (0..256).map(|slot| (slot, [0u32; 64])).collect::<Vec<_>>();
    assert!(plan(&writes, base, wide).is_none());
}
