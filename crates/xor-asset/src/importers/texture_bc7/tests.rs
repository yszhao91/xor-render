use super::*;
use crate::TexturePayload;
use std::sync::Arc;

pub(crate) fn derived(author: &TexturePayload) -> CookedBc7Chain {
    let mips: Vec<_> = author
        .mips
        .iter()
        .map(|m| Bc7Mip {
            width: m.width,
            height: m.height,
            blocks: Arc::from(vec![
                17u8;
                (m.width as usize).div_ceil(4)
                    * (m.height as usize).div_ceil(4)
                    * 16
            ]),
        })
        .collect();
    CookedBc7Chain {
        author_mips_digest: author_digest(
            author.srgb,
            author
                .mips
                .iter()
                .map(|m| (m.width, m.height, m.rgba8.as_ref())),
        )
        .unwrap(),
        encoder_profile_fingerprint: [7; 32],
        encoded_payload_digest: encoded_payload_digest(&mips).unwrap(),
        mips,
    }
}
#[test]
fn bc7_author_block_digests_reject_corruption_dimensions_and_unbounded_chains() {
    let author = TexturePayload::new(
        true,
        8,
        8,
        vec![vec![31; 256], vec![63; 64], vec![127; 16], vec![255; 4]],
    )
    .unwrap();
    let chain = derived(&author);
    let validate = |c: &CookedBc7Chain| {
        c.validate_against_author(
            author.srgb,
            author
                .mips
                .iter()
                .map(|m| (m.width, m.height, m.rgba8.as_ref())),
        )
    };
    validate(&chain).unwrap();
    assert_eq!(
        chain.mips.iter().map(|m| m.blocks.len()).sum::<usize>(),
        112
    );
    assert_ne!(
        author_digest(
            false,
            author
                .mips
                .iter()
                .map(|m| (m.width, m.height, m.rgba8.as_ref()))
        )
        .unwrap(),
        chain.author_mips_digest
    );
    let mut bad = chain.clone();
    bad.mips[1].blocks = Arc::from(vec![8u8; 16]);
    assert!(validate(&bad).is_err());
    let mut bad = chain.clone();
    bad.mips[1].width = 2;
    assert!(validate(&bad).is_err());
    let mut bad = chain.clone();
    bad.mips[0].blocks = Arc::from(vec![0u8; 63]);
    assert!(validate(&bad).is_err());
    let one = [0u8; 4];
    assert!(author_digest(false, [(u32::MAX, u32::MAX, one.as_slice())]).is_err());
    assert!(author_digest(false, std::iter::repeat_n((1, 1, one.as_slice()), 33)).is_err());
    assert!(author_digest(false, [(1, 1, one.as_slice()), (1, 1, one.as_slice())]).is_err());
    assert!(
        encoded_payload_digest_from_mips(std::iter::repeat_n((1, 1, one.as_slice()), 33)).is_err()
    );
    assert_eq!(
        encoded_payload_digest_from_mips(chain.mips.iter().map(|m| (
            m.width,
            m.height,
            m.blocks.as_ref()
        )))
        .unwrap(),
        chain.encoded_payload_digest
    );
}
