//! 12来源/两域摘要和旧布局合并合同；假块只验证codec，不声称编码器质量。
use super::*;
use crate::{TextureMipProvenance, TextureMipRecipe};
#[test]
fn quality_payload_v12_preserves_recipe_author_bc7_and_rejects_unknown_tags() {
    let mut source = TexturePayload::new(false, 2, 2, vec![vec![42; 16], vec![84; 4]]).unwrap();
    let old = source.encode().unwrap();
    assert_eq!(&old[..8], b"XORTEX10");
    source.mip_provenance = Some(TextureMipProvenance::v1(TextureMipRecipe::LinearData).unwrap());
    let raw12 = source.encode().unwrap();
    assert_eq!(&raw12[..8], b"XORTEX12");
    assert_eq!(&raw12[8..13], &[0, 1, 1, 0, 3]);
    assert_eq!(TexturePayload::decode(&raw12).unwrap(), source);
    let mips: Vec<_> = source
        .mips
        .iter()
        .map(|m| crate::Bc7Mip {
            width: m.width,
            height: m.height,
            blocks: Arc::from([13u8; 16]),
        })
        .collect();
    source.cooked_bc7 = Some(Arc::new(CookedBc7Chain {
        author_mips_digest: crate::author_digest(
            source.srgb,
            source
                .mips
                .iter()
                .map(|m| (m.width, m.height, m.rgba8.as_ref())),
        )
        .unwrap(),
        encoder_profile_fingerprint: [5; 32],
        encoded_payload_digest: crate::encoded_payload_digest(&mips).unwrap(),
        mips,
    }));
    let both = source.encode().unwrap();
    assert_eq!(TexturePayload::decode(&both).unwrap(), source);
    for (offset, value) in [(8, 2), (9, 2), (10, 2), (12, 0), (12, 6)] {
        let mut bad = both.clone();
        bad[offset] = value;
        assert!(TexturePayload::decode(&bad).is_err());
    }
    let mut wrong_color = both.clone();
    wrong_color[8] = 1;
    assert!(TexturePayload::decode(&wrong_color).is_err());
    let mut bad = both.clone();
    *bad.last_mut().unwrap() ^= 1;
    assert!(TexturePayload::decode(&bad).is_err());
    assert!(TexturePayload::decode(&both[..both.len() - 1]).is_err());
    let mut trailing = both;
    trailing.push(0);
    assert!(TexturePayload::decode(&trailing).is_err());
    source.mip_provenance = None;
    let old11 = source.encode().unwrap();
    assert_eq!(&old11[..8], b"XORTEX11");
    assert_eq!(TexturePayload::decode(&old11).unwrap(), source);
    assert!(TextureMipProvenance::v1(TextureMipRecipe::LegacyBytes).is_err());
}
