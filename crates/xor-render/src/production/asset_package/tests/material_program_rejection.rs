//! 原生文本/ABI/版本与同一typed银行联合额度负控，不能降级或反序列化可信Naga。
use super::material_program::{base, native};
use super::*;

#[test]
fn native_package_rejects_old_versions_wrong_abi_and_invalid_source() {
    let program = native();
    let assets = RenderAssetSnapshot {
        materials: vec![base("native", program.clone())],
        ..Default::default()
    };
    let limits = RenderAssetPackageLimits::default();
    let encoded =
        encode_render_asset_package(&assets, &RuntimeRenderOptions::default(), limits).unwrap();
    for version in 0_u32..crate::production::RENDER_ASSET_PACKAGE_VERSION {
        let mut downgraded = encoded.metadata().to_vec();
        downgraded[8..12].copy_from_slice(&version.to_le_bytes());
        assert!(
            matches!(decode_render_asset_package(&downgraded, encoded.payload(), limits),
            Err(RenderAssetPackageError::UnsupportedVersion(v)) if v == version)
        );
    }
    let artifact = super::super::program_source::encode_native(&program).unwrap();
    let start = encoded
        .metadata()
        .windows(artifact.len())
        .position(|w| w == artifact)
        .unwrap();
    let abi = xor_xsl::native_wgsl::ABI_VERSION.as_bytes();
    let offset = artifact.windows(abi.len()).position(|w| w == abi).unwrap();
    for version in *b"123" {
        let mut old_abi = encoded.metadata().to_vec();
        old_abi[start + offset + abi.len() - 1] = version;
        assert!(decode_render_asset_package(&old_abi, encoded.payload(), limits).is_err());
    }
    let mut corrupted = encoded.metadata().to_vec();
    corrupted[start + offset] = b'z';
    assert!(decode_render_asset_package(&corrupted, encoded.payload(), limits).is_err());
    let offset = artifact
        .windows(b"fn material".len())
        .position(|w| w == b"fn material")
        .unwrap();
    let mut corrupted = encoded.metadata().to_vec();
    corrupted[start + offset + 3] = b'x';
    assert!(decode_render_asset_package(&corrupted, encoded.payload(), limits).is_err());
    for strict in [
        RenderAssetPackageLimits {
            max_decoded_payload_bytes: 0,
            ..limits
        },
        RenderAssetPackageLimits {
            max_total_string_bytes: artifact.len() as u64 - 1,
            ..limits
        },
    ] {
        assert!(
            encode_render_asset_package(&assets, &RuntimeRenderOptions::default(), strict).is_err()
        );
        assert!(
            decode_render_asset_package(encoded.metadata(), encoded.payload(), strict).is_err()
        );
    }
}

#[test]
fn native_cold_work_preflight_and_typed_bank_share_original_budget() {
    let program = native();
    let assets = RenderAssetSnapshot {
        materials: vec![base("native", program.clone())],
        ..Default::default()
    };
    let options = RuntimeRenderOptions::default();
    let artifact = super::super::program_source::encode_native(&program).unwrap();
    let working =
        xor_xsl::native_wgsl::compile_working_bytes(xor_xsl::native_wgsl::MAX_SOURCE_BYTES)
            .unwrap();
    let cold = working + artifact.len() as u64;
    let wrapper = super::super::program_source::ready_wrapper_bytes();
    let limits = RenderAssetPackageLimits {
        max_decoded_payload_bytes: cold + wrapper,
        ..Default::default()
    };
    let accepted = encode_render_asset_package(&assets, &options, limits).unwrap();
    let loaded =
        decode_render_asset_package(accepted.metadata(), accepted.payload(), limits).unwrap();
    assert_eq!(
        loaded.stats.decoded_unique_payload_bytes,
        super::super::program_source::retained_bytes(&program).unwrap() + wrapper
    );
    let strict = RenderAssetPackageLimits {
        max_decoded_payload_bytes: limits.max_decoded_payload_bytes - 1,
        ..limits
    };
    assert_eq!(
        encode_render_asset_package(&assets, &options, strict).unwrap_err(),
        RenderAssetPackageError::LimitExceeded {
            field: "材质图冷工作",
            requested: cold,
            max: cold - 1,
        }
    );
    assert_eq!(
        decode_render_asset_package(accepted.metadata(), accepted.payload(), strict).unwrap_err(),
        RenderAssetPackageError::LimitExceeded {
            field: "原生材质冷编译工作",
            requested: cold,
            max: cold - 1,
        }
    );
    let mut with_bank = assets;
    with_bank.textures.push(RenderTextureAsset {
        key: "typed-bank".into(),
        revision: 1,
        srgb: true,
        mip_provenance: None,
        cooked_bc7: None,
        mips: vec![RenderTextureMip {
            width: 1,
            height: 1,
            rgba8: Arc::from([255_u8; 4]),
        }],
    });
    assert!(
        encode_render_asset_package(&with_bank, &options, limits).is_err(),
        "原typed银行4B也必须先占用联合余额"
    );
    let joint = RenderAssetPackageLimits {
        max_decoded_payload_bytes: limits.max_decoded_payload_bytes + 4,
        ..limits
    };
    let encoded = encode_render_asset_package(&with_bank, &options, joint).unwrap();
    assert!(decode_render_asset_package(encoded.metadata(), encoded.payload(), limits).is_err());
    let loaded_with_bank =
        decode_render_asset_package(encoded.metadata(), encoded.payload(), joint).unwrap();
    assert_eq!(
        loaded_with_bank.stats.decoded_unique_payload_bytes,
        loaded.stats.decoded_unique_payload_bytes + 4
    );
}
