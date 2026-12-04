//! 公开字节入口接受宿主已取得的数据；不依赖路径、Tokio、临时目录或新解码器。
use xor_asset::{
    EnvironmentImportContext, EnvironmentImportSettings, EnvironmentImporter, HeightfieldLimits,
    HeightfieldPayload, TexturePayload,
};

#[test]
fn host_bytes_keep_height_texture_and_linear_radiance_contracts() {
    // 原高度场合同最小为3×3；字节入口不得绕过相同的尺寸准入。
    let samples = [0_u16, u16::MAX, 32768, 16384, 0, 0, 0, 0, 0];
    let bytes: Vec<_> = samples.into_iter().flat_map(u16::to_le_bytes).collect();
    let height =
        HeightfieldPayload::from_square_r16_le(&bytes, HeightfieldLimits::default()).unwrap();
    assert_eq!((height.width(), height.height()), (3, 3));
    assert_eq!(&height.heights()[..2], &[0.0, 1.0]);
    assert!(
        HeightfieldPayload::from_square_r16_le(&bytes[..8], HeightfieldLimits::default()).is_err()
    );

    let pixels = vec![255, 0, 0, 255];
    let texture = TexturePayload::new(true, 1, 1, vec![pixels.clone()]).unwrap();
    let encoded = texture.encode().unwrap();
    let decoded = TexturePayload::decode(&encoded).unwrap();
    assert!(decoded.srgb);
    assert_eq!(decoded.mips[0].rgba8.as_ref(), pixels);
    assert!(TexturePayload::decode(&encoded[..encoded.len() - 1]).is_err());

    let mut hdr = b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 1 +X 2\n".to_vec();
    hdr.extend_from_slice(&[128, 64, 32, 129, 128, 64, 32, 130]);
    let context = EnvironmentImportContext::default();
    let environment = EnvironmentImporter::load_payload_bytes(
        &hdr,
        &EnvironmentImportSettings::default(),
        &context,
    )
    .unwrap();
    assert_eq!(
        environment.rgba32f(),
        &[[1.0, 0.5, 0.25, 1.0], [2.0, 1.0, 0.5, 1.0]]
    );
    let limited = EnvironmentImportContext {
        max_file_bytes: hdr.len() as u64 - 1,
        ..context
    };
    assert!(EnvironmentImporter::load_payload_bytes(
        &hdr,
        &EnvironmentImportSettings::default(),
        &limited
    )
    .is_err());
}

#[cfg(target_arch = "wasm32")]
#[test]
fn browser_thread_loader_rejects_and_host_future_may_be_non_send() {
    use std::{future::Future, path::Path, rc::Rc};
    use xor_asset::ResourceLoader;
    assert!(xor_asset::AsyncLoader::new().is_err());
    struct HostBytes;
    impl ResourceLoader for HostBytes {
        fn extensions(&self) -> &[&str] {
            &["bin"]
        }
        fn load_sync(&self, _: &Path) -> xor_base::XorResult<Vec<u8>> {
            Err(xor_base::XorError::message("只使用宿主异步字节"))
        }
        fn load_async(&self, _: &Path) -> impl Future<Output = xor_base::XorResult<Vec<u8>>> {
            async {
                let bytes = Rc::new(vec![1_u8, 2, 3]);
                std::future::ready(()).await;
                Ok(bytes.as_ref().clone())
            }
        }
    }
    drop(HostBytes.load_async(Path::new("host.bin")));
    #[cfg(feature = "hot-reload")]
    assert!(xor_asset::FileWatcher::new("/").is_err());
}
