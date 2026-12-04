//! 长度/UTF8/语义/digest/所有float与exact-one-byte-less均在大像素分配前拒绝。
use super::*;

#[test]
fn environment_payload_codec_rejects_malformed_domains_and_exact_capacity() {
    let payload = source();
    let defaults = EnvironmentPayloadLimits::default();
    let encoded = encode_environment_payload(&payload, defaults).unwrap();
    let metadata_len = u64::from_le_bytes(encoded[24..32].try_into().unwrap());
    let exact = EnvironmentPayloadLimits {
        max_encoded_bytes: encoded.len() as u64,
        max_metadata_bytes: metadata_len,
        max_cpu_peak_bytes: encoded.len() as u64 + 64 + 8 * metadata_len,
        ..defaults
    };
    assert!(decode_environment_payload(&encoded, exact).is_ok());
    assert!(decode_environment_payload(
        &encoded,
        EnvironmentPayloadLimits {
            max_cpu_peak_bytes: exact.max_cpu_peak_bytes - 1,
            ..exact
        }
    )
    .is_err());
    assert!(probe_environment_payload(
        &encoded,
        EnvironmentPayloadLimits {
            max_encoded_bytes: exact.max_encoded_bytes - 1,
            ..exact
        }
    )
    .is_err());
    assert!(probe_environment_payload(
        &encoded,
        EnvironmentPayloadLimits {
            max_metadata_bytes: metadata_len - 1,
            ..exact
        }
    )
    .is_err());
    let encode_peak = encoded.len() as u64 + 32 + 8 * metadata_len;
    assert!(encode_environment_payload(
        &payload,
        EnvironmentPayloadLimits {
            max_cpu_peak_bytes: encode_peak,
            ..defaults
        }
    )
    .is_ok());
    assert!(encoded_environment_payload_byte_len(
        &payload,
        EnvironmentPayloadLimits {
            max_cpu_peak_bytes: encode_peak - 1,
            ..defaults
        }
    )
    .is_err());
    for offset in [0, 8, 12, 16, 24, 32, 40, encoded.len() - 1] {
        let mut bad = encoded.clone();
        bad[offset] ^= 1;
        assert!(
            probe_environment_payload(&bad, defaults).is_err(),
            "原始offset{offset}"
        );
    }
    for (offset, byte) in [(72, 2), (76, 7), (77, 1), (78, 2), (79, 1), (168, 0xff)] {
        let mut bad = encoded.clone();
        bad[offset] = byte;
        resign(&mut bad);
        assert!(
            probe_environment_payload(&bad, defaults).is_err(),
            "重签offset{offset}"
        );
    }
    let mut bad = encoded.clone();
    bad[80..84].copy_from_slice(&u32::MAX.to_le_bytes());
    resign(&mut bad);
    assert!(probe_environment_payload(&bad, defaults).is_err());
    let pixels = encoded.len() - 32;
    for (offset, value) in [
        (pixels, f32::NAN),
        (pixels, -1.0),
        (pixels, 65505.0),
        (pixels + 12, 0.0),
    ] {
        let mut bad = encoded.clone();
        bad[offset..offset + 4].copy_from_slice(&value.to_bits().to_le_bytes());
        resign(&mut bad);
        assert!(probe_environment_payload(&bad, defaults).is_err());
    }
    let mut trailing = encoded.clone();
    trailing.push(0);
    assert!(probe_environment_payload(&trailing, defaults).is_err());
    assert!(probe_environment_payload(&encoded[..encoded.len() - 1], defaults).is_err());
}
