use super::*;
use std::sync::Arc;
#[test]
fn terrain_heightfield_source_preserves_signed_bits_and_borrowed_budget_gate() {
    let mut heights = vec![0.0; 17 * 17];
    heights[1] = -0.0;
    heights[2] = -14.25;
    heights[3] = 90.5;
    let source =
        HeightfieldPayload::from_heights(17, 17, Arc::from(heights), Default::default()).unwrap();
    let bytes = encode_heightfield_payload(&source, Default::default()).unwrap();
    let probe = probe_heightfield_payload(&bytes, Default::default()).unwrap();
    assert_eq!(probe.decoded_bytes(), 17 * 17 * 4);
    assert_eq!(
        bytes.len() as u64,
        encoded_heightfield_payload_byte_len(&source, Default::default()).unwrap()
    );
    let restored = decode_heightfield_payload(&bytes, Default::default()).unwrap();
    assert_eq!(
        restored
            .heights()
            .iter()
            .map(|v| v.to_bits())
            .collect::<Vec<_>>(),
        source
            .heights()
            .iter()
            .map(|v| v.to_bits())
            .collect::<Vec<_>>()
    );
    let mut wrong = bytes.clone();
    wrong[60] ^= 1;
    assert!(probe_heightfield_payload(&wrong, Default::default()).is_err());
    wrong = bytes.clone();
    wrong.push(0);
    assert!(probe_heightfield_payload(&wrong, Default::default()).is_err());
    assert!(decode_heightfield_payload(
        &bytes,
        HeightfieldLimits {
            max_source_bytes: source.logical_bytes() - 1,
            ..Default::default()
        }
    )
    .is_err());
    assert!(decode_heightfield_payload(
        &bytes,
        HeightfieldLimits {
            max_cpu_peak_bytes: source.logical_bytes() * 3 - 1,
            ..Default::default()
        }
    )
    .is_err());
    assert!(
        HeightfieldPayload::from_heights(3, 3, Arc::from([f32::NAN; 9]), Default::default())
            .is_err()
    );
}
