use super::fixture::payload;
use crate::{TextureImporter, TexturePayload};
#[test]
fn selective_13_roundtrip_preserves_10_11_12_and_rejects_corruption() {
    let bytes = [20, 90, 240, 255].repeat(16);
    let mut old = payload([4, 4], &bytes, 0, false, false);
    let mut new = payload([4, 4], &bytes, 0, false, true);
    for derived in [false, true] {
        if derived {
            let mips = old
                .mips
                .iter()
                .map(|m| crate::Bc7Mip {
                    width: m.width,
                    height: m.height,
                    blocks: std::sync::Arc::from(vec![0u8; 16]),
                })
                .collect::<Vec<_>>();
            let chain = crate::CookedBc7Chain {
                author_mips_digest: crate::author_digest(
                    false,
                    old.mips
                        .iter()
                        .map(|m| (m.width, m.height, m.rgba8.as_ref())),
                )
                .unwrap(),
                encoder_profile_fingerprint: [1; 32],
                encoded_payload_digest: crate::encoded_payload_digest(&mips).unwrap(),
                mips,
            };
            let chain = std::sync::Arc::new(chain);
            old.cooked_bc7 = Some(chain.clone());
            new.cooked_bc7 = Some(chain);
        }
        let original = old.encode().unwrap();
        assert_eq!(&original[..8], b"XORTEX12");
        let encoded = new.encode().unwrap();
        assert_eq!(&encoded[..8], b"XORTEX13");
        let moments = new.normal_statistics.as_ref().unwrap();
        let bank = moments.encode().unwrap();
        assert_eq!(bank.len() as u64, moments.encoded_byte_len().unwrap());
        assert_eq!(
            crate::NormalMomentChain::inspect_encoded(&bank).unwrap(),
            moments.logical_bytes().unwrap()
        );
        assert_eq!(
            &crate::NormalMomentChain::decode(&bank).unwrap(),
            moments.as_ref()
        );
        crate::NormalMomentChain::validate_encoded_against_author(
            &bank,
            false,
            new.mip_provenance,
            new.mips
                .iter()
                .map(|m| (m.width, m.height, m.rgba8.as_ref())),
        )
        .unwrap();
        assert!(crate::NormalMomentChain::validate_encoded_against_author(
            &bank,
            true,
            new.mip_provenance,
            new.mips
                .iter()
                .map(|m| (m.width, m.height, m.rgba8.as_ref()))
        )
        .is_err());
        let mut trailing_bank = bank.clone();
        trailing_bank.push(0);
        assert!(crate::NormalMomentChain::inspect_encoded(&trailing_bank).is_err());
        TexturePayload::validate_encoded(&encoded).unwrap();
        assert_eq!(TexturePayload::decode(&encoded).unwrap(), new);
        let mut without = new.clone();
        without.normal_statistics = None;
        assert_eq!(without.encode().unwrap(), original);
        let section = original.len();
        for index in [
            section,
            section + 10,
            section + 11,
            section + 12,
            section + 44,
            section + 76,
            section + 108,
            encoded.len() - 1,
        ] {
            let mut corrupt = encoded.clone();
            corrupt[index] ^= 128;
            assert!(
                TexturePayload::validate_encoded(&corrupt).is_err(),
                "拒绝统计字段/摘要/字节{index}"
            );
        }
        let mut trailing = encoded.clone();
        trailing.push(0);
        assert!(TexturePayload::decode(&trailing).is_err());
        assert!(TexturePayload::decode(&encoded[..encoded.len() - 1]).is_err());
    }
    old.mip_provenance = None;
    assert_eq!(&old.encode().unwrap()[..8], b"XORTEX11");
    old.cooked_bc7 = None;
    assert_eq!(&old.encode().unwrap()[..8], b"XORTEX10");
    let mut exact = b"XORTEX10".to_vec();
    exact.push(0);
    exact.extend_from_slice(&[1, 0, 0, 0]);
    exact.extend_from_slice(&[
        1, 0, 0, 0, 1, 0, 0, 0, 4, 0, 0, 0, 0, 0, 0, 0, 20, 90, 240, 255,
    ]);
    assert_eq!(
        TexturePayload::new(false, 1, 1, vec![vec![20, 90, 240, 255]])
            .unwrap()
            .encode()
            .unwrap(),
        exact
    );
}

#[test]
fn metadata_opt_in_is_canonical_and_dormant_never_swallowed() {
    use crate::{AssetImporter, ImportOptions};
    let importer = TextureImporter::new();
    let old = ImportOptions::default();
    assert_eq!(importer.normalize_options(&old).unwrap().as_ref(), &old);
    let mut disabled = old.clone();
    disabled
        .metadata
        .insert("normal_statistics".into(), "disabled".into());
    assert_eq!(
        importer.normalize_options(&disabled).unwrap().as_ref(),
        &old
    );
    let mut enabled = old.clone();
    enabled
        .metadata
        .insert("normal_statistics".into(), "moments-v1".into());
    assert!(importer.normalize_options(&enabled).is_err());
    enabled
        .metadata
        .insert("mip_recipe".into(), "normal-y-plus-v1".into());
    enabled.metadata.insert("srgb".into(), "false".into());
    let normalized = importer.normalize_options(&enabled).unwrap().into_owned();
    assert_eq!(normalized.metadata["normal_statistics"], "moments-v1");
    assert_eq!(
        importer.normalize_options(&normalized).unwrap().as_ref(),
        &normalized
    );
    let factory = TextureImporter::new().with_settings(crate::TextureImportSettings {
        srgb: false,
        mip_recipe: crate::TextureMipRecipe::TangentNormal {
            source_y: crate::TextureNormalY::Positive,
        },
        normal_statistics: crate::TextureNormalStatistics::MomentsV1,
        ..Default::default()
    });
    let mut override_off = ImportOptions::default();
    override_off
        .metadata
        .insert("normal_statistics".into(), "disabled".into());
    let fixed = factory
        .normalize_options(&override_off)
        .unwrap()
        .into_owned();
    assert_eq!(fixed.metadata["normal_statistics"], "disabled");
    assert_eq!(factory.normalize_options(&fixed).unwrap().as_ref(), &fixed);
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("normal.png");
    image::RgbaImage::from_pixel(4, 4, image::Rgba([128, 128, 255, 255]))
        .save(&path)
        .unwrap();
    let (bytes, _) = factory.import(&path, &override_off).unwrap();
    assert!(TexturePayload::decode(&bytes)
        .unwrap()
        .normal_statistics
        .is_none());
    enabled
        .metadata
        .insert("normal_statistics".into(), "unknown".into());
    assert!(importer.normalize_options(&enabled).is_err());
}
