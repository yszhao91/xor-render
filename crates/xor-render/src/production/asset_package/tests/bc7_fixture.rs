//! root已实际编码成功的官方KTX原件；这里只构造有配对身份的冷数据。
use crate::production::{RenderTextureAsset, RenderTextureMip};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use xor_asset::{Bc7Mip, CookedBc7Chain};

pub(in crate::production::asset_package::tests) fn texture() -> RenderTextureAsset {
    let raw: [&[u8]; 4] = [
        include_bytes!("fixtures/bc7-mip0.rgba8"),
        include_bytes!("fixtures/bc7-mip1.rgba8"),
        include_bytes!("fixtures/bc7-mip2.rgba8"),
        include_bytes!("fixtures/bc7-mip3.rgba8"),
    ];
    let blocks: [&[u8]; 4] = [
        include_bytes!("fixtures/bc7-mip0.blocks"),
        include_bytes!("fixtures/bc7-mip1.blocks"),
        include_bytes!("fixtures/bc7-mip2.blocks"),
        include_bytes!("fixtures/bc7-mip3.blocks"),
    ];
    let mips: Vec<_> = raw
        .iter()
        .enumerate()
        .map(|(i, bytes)| RenderTextureMip {
            width: 8 >> i,
            height: 8 >> i,
            rgba8: Arc::from(*bytes),
        })
        .collect();
    let compressed: Vec<_> = blocks
        .iter()
        .enumerate()
        .map(|(i, bytes)| Bc7Mip {
            width: 8 >> i,
            height: 8 >> i,
            blocks: Arc::from(*bytes),
        })
        .collect();
    let chain = CookedBc7Chain {
        author_mips_digest: xor_asset::author_digest(
            true,
            mips.iter().map(|m| (m.width, m.height, m.rgba8.as_ref())),
        )
        .unwrap(),
        encoder_profile_fingerprint: Sha256::digest(include_bytes!(
            "fixtures/bc7-probe-profile.txt"
        ))
        .into(),
        encoded_payload_digest: xor_asset::encoded_payload_digest(&compressed).unwrap(),
        mips: compressed,
    };
    RenderTextureAsset {
        key: "bc7".into(),
        revision: 73,
        srgb: true,
        mips,
        cooked_bc7: Some(Arc::new(chain)),
        mip_provenance: None,
    }
}
