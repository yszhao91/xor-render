use super::super::*;
use std::sync::Arc;
fn source() -> TerrainControlPayload {
    TerrainControlPayload::from_rgba(
        2,
        3,
        Arc::from([
            0, 0, 0, 0, 255, 0, 0, 255, 0, 64, 0, 64, 3, 4, 5, 12, 0, 0, 255, 255, 20, 30, 40, 90,
        ]),
        Default::default(),
    )
    .unwrap()
}
#[test]
fn rectangular_control_wire_roundtrip_digest_and_borrowed_invariant_checks() {
    let source = source();
    let limits = TerrainControlLimits::default();
    let bytes = encode_terrain_control_payload(&source, limits).unwrap();
    assert_eq!(
        bytes.len() as u64,
        encoded_terrain_control_payload_byte_len(&source, limits).unwrap()
    );
    let probe = probe_terrain_control_payload(&bytes, limits).unwrap();
    assert_eq!((probe.width, probe.height), (2, 3));
    assert_eq!(
        probe.rgba.as_ptr(),
        bytes[48..].as_ptr(),
        "预检借原wire，不先建大Arc"
    );
    assert_eq!(probe.source_digest, source.source_digest());
    assert_eq!(
        decode_terrain_control_payload(&bytes, limits).unwrap(),
        source
    );
    let reshaped = TerrainControlPayload::from_rgba(3, 2, source.rgba_arc(), limits).unwrap();
    assert_ne!(source.source_digest(), reshaped.source_digest());
    for length in [0, 7, 47, bytes.len() - 1] {
        assert!(probe_terrain_control_payload(&bytes[..length], limits).is_err());
    }
    let mut bad = bytes.clone();
    bad.push(0);
    assert!(probe_terrain_control_payload(&bad, limits).is_err());
    let mut bad = bytes.clone();
    bad[16] ^= 1;
    assert!(probe_terrain_control_payload(&bad, limits).is_err());
    let mut bad = bytes.clone();
    bad[48] = 1;
    assert!(probe_terrain_control_payload(&bad, limits).is_err());
    let mut bad = bytes;
    bad[..8].copy_from_slice(b"XORTCL02");
    assert!(probe_terrain_control_payload(&bad, limits).is_err());
    assert!(TerrainControlPayload::from_rgba(2, 2, Arc::from([255; 16]), limits).is_err());
    assert!(TerrainControlPayload::from_rgba(2, 2, Arc::from([0; 15]), limits).is_err());
    assert!(TerrainControlPayload::automatic(1, 2, limits).is_err());
    assert!(TerrainControlPayload::automatic(
        2050,
        2,
        TerrainControlLimits {
            max_dimension: u32::MAX,
            ..limits
        }
    )
    .is_err());
}
#[test]
fn control_source_wire_decode_and_retained_peak_budgets_are_exact() {
    let source = source();
    let limits = TerrainControlLimits::default();
    let raw = source.logical_bytes();
    let wire = encode_terrain_control_payload(&source, limits).unwrap();
    let encode_peak = raw * 2 + 48;
    assert!(encode_terrain_control_payload(
        &source,
        TerrainControlLimits {
            max_cpu_peak_bytes: encode_peak - 1,
            ..limits
        }
    )
    .is_err());
    assert!(encode_terrain_control_payload(
        &source,
        TerrainControlLimits {
            max_cpu_peak_bytes: encode_peak,
            ..limits
        }
    )
    .is_ok());
    let decode_peak = raw * 3 + 48 + 17;
    assert!(decode_terrain_control_payload(
        &wire,
        TerrainControlLimits {
            max_cpu_peak_bytes: decode_peak - 1,
            retained_source_bytes: 17,
            ..limits
        }
    )
    .is_err());
    assert!(decode_terrain_control_payload(
        &wire,
        TerrainControlLimits {
            max_cpu_peak_bytes: decode_peak,
            retained_source_bytes: 17,
            ..limits
        }
    )
    .is_ok());
    assert!(probe_terrain_control_payload(
        &wire,
        TerrainControlLimits {
            max_payload_bytes: raw - 1,
            ..limits
        }
    )
    .is_err());
}
