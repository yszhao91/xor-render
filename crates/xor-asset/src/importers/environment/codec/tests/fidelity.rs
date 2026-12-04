//! 全字段floatbits与原曝光文本保真；借用预检不复制规范像素段。
use super::*;

#[test]
fn environment_payload_codec_preserves_rgba_bits_exposure_and_borrowed_preflight() {
    let imported = source();
    let values = [
        [-0.0, f32::from_bits(1), 65504.0, 1.0],
        [2.0, 3.0, 4.0, 1.0],
    ];
    let payload = super::super::super::EnvironmentPayload::from_rgba32f(
        2,
        1,
        values.to_vec().into(),
        imported.metadata().clone(),
    )
    .unwrap();
    let limits = EnvironmentPayloadLimits::default();
    let encoded = encode_environment_payload(&payload, limits).unwrap();
    assert_eq!(
        encoded.len() as u64,
        encoded_environment_payload_byte_len(&payload, limits).unwrap()
    );
    assert_eq!(&encoded[..8], b"XORENV01");
    let probe = probe_environment_payload(&encoded, limits).unwrap();
    assert_eq!(
        (probe.width(), probe.height(), probe.decoded_bytes()),
        (2, 1, 32)
    );
    assert_eq!(probe.encoded_bytes(), encoded.len() as u64);
    assert_eq!(
        probe.rgba32f_bytes().as_ptr(),
        encoded[encoded.len() - 32..].as_ptr()
    );
    assert_eq!(probe.metadata().exposure_encoded(), &["1.2500", "2e0"]);
    assert_eq!(
        probe
            .metadata()
            .exposure_values()
            .iter()
            .map(|n| n.to_bits())
            .collect::<Vec<_>>(),
        [1.25_f64.to_bits(), 2.0_f64.to_bits()]
    );
    assert_eq!(
        probe.metadata().exposure_product().to_bits(),
        2.5_f64.to_bits()
    );
    assert_eq!(
        probe.metadata().declared_primaries().unwrap()[0].to_bits(),
        0.6400001_f64.to_bits()
    );
    assert_eq!(
        probe.metadata_dynamic_bytes(),
        2 * (8 + std::mem::size_of::<String>() as u64) + 9
    );
    let decoded = decode_environment_payload(&encoded, limits).unwrap();
    for (actual, expected) in decoded
        .rgba32f()
        .iter()
        .flatten()
        .zip(values.iter().flatten())
    {
        assert_eq!(actual.to_bits(), expected.to_bits());
    }
    assert_eq!(
        encode_environment_payload(&decoded, limits).unwrap(),
        encoded
    );
    assert_eq!(decoded.metadata(), payload.metadata());
    assert_eq!(
        encoded_environment_payload_decoded_bytes(&payload, limits).unwrap(),
        probe.decoded_bytes() + decoded.metadata().dynamic_capacity_bytes().unwrap()
    );
    assert_eq!(
        probe.metadata_dynamic_bytes(),
        decoded.metadata().dynamic_capacity_bytes().unwrap()
    );
    let source_wire = encode_environment_payload(&imported, limits).unwrap();
    let rebuilt_probe = probe_environment_payload(&source_wire, limits).unwrap();
    assert_eq!(
        encoded_environment_payload_decoded_bytes(&imported, limits).unwrap(),
        rebuilt_probe.decoded_bytes() + rebuilt_probe.metadata_dynamic_bytes()
    );
}
