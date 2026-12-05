use super::*;
use crate::{author_digest, encoded_payload_digest, Bc7Mip};

#[test]
fn payload_round_trips_and_rejects_truncation() {
    let payload = TexturePayload::new(true, 2, 2, vec![vec![128; 16], vec![64; 4]]).unwrap();
    let encoded = payload.encode().unwrap();
    let mut old = b"XORTEX10".to_vec();
    old.push(1);
    old.extend_from_slice(&2u32.to_le_bytes());
    for mip in &payload.mips {
        old.extend_from_slice(&mip.width.to_le_bytes());
        old.extend_from_slice(&mip.height.to_le_bytes());
        old.extend_from_slice(&(mip.rgba8.len() as u64).to_le_bytes());
        old.extend_from_slice(&mip.rgba8);
    }
    assert_eq!(encoded, old, "默认 RGBA 保持历史字节布局");
    assert_eq!(TexturePayload::decode(&encoded).unwrap(), payload);
    assert!(TexturePayload::decode(&encoded[..encoded.len() - 1]).is_err());
}
#[test]
fn bc7_payload_v11_preserves_author_and_rejects_malformed_before_owned_output() {
    let mut payload =
        TexturePayload::new(false, 4, 4, vec![vec![42; 64], vec![84; 16], vec![168; 4]]).unwrap();
    let mips: Vec<_> = payload
        .mips
        .iter()
        .map(|m| Bc7Mip {
            width: m.width,
            height: m.height,
            blocks: Arc::from([13u8; 16]),
        })
        .collect();
    payload.cooked_bc7 = Some(Arc::new(CookedBc7Chain {
        author_mips_digest: author_digest(
            payload.srgb,
            payload
                .mips
                .iter()
                .map(|m| (m.width, m.height, m.rgba8.as_ref())),
        )
        .unwrap(),
        encoder_profile_fingerprint: [5; 32],
        encoded_payload_digest: encoded_payload_digest(&mips).unwrap(),
        mips,
    }));
    let bytes = payload.encode().unwrap();
    assert_eq!(&bytes[..8], b"XORTEX11");
    assert_eq!(TexturePayload::decode(&bytes).unwrap(), payload);
    let mut bad = bytes.clone();
    bad[8] = 2;
    assert!(TexturePayload::decode(&bad).is_err());
    let mut bad = bytes.clone();
    *bad.last_mut().unwrap() ^= 1;
    assert!(TexturePayload::decode(&bad).is_err());
    let mut bad = bytes.clone();
    bad[29] ^= 1;
    assert!(TexturePayload::decode(&bad).is_err());
    let mut bad = bytes.clone();
    bad[21..29].copy_from_slice(&u64::MAX.to_le_bytes());
    assert!(TexturePayload::decode(&bad).is_err());
    let mut bad = bytes.clone();
    bad.extend_from_slice(&[0]);
    assert!(TexturePayload::decode(&bad).is_err());
    assert!(TexturePayload::decode(&bytes[..bytes.len() - 1]).is_err());
    let mut unknown = bytes;
    unknown[..8].copy_from_slice(b"XORTEX13");
    assert!(TexturePayload::decode(&unknown).is_err());
}
