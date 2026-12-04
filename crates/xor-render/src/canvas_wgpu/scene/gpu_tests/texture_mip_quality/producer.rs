//! 固定PNG进入实际Cook；expected只借预先手写黄金，不复用被测滤波生成参考。
use super::{fixture as f, *};
use xor_asset::{AssetId, ImportOptions, ImportPipeline, TextureImporter, TexturePayload};

struct Sources(std::path::PathBuf);
impl Sources {
    fn new() -> Self {
        let nonce = web_time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("xor-e55-{}-{nonce}", std::process::id()));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Sources {
    fn drop(&mut self) {
        // 只删除本次实际创建的五个固定文件及空目录；没有递归删除或跨shell路径拼接。
        for slot in 0..5 {
            let _ = std::fs::remove_file(self.0.join(format!("slot-{slot}.png")));
        }
        let _ = std::fs::remove_dir(&self.0);
    }
}
pub(super) fn cook() -> Vec<RenderTextureAsset> {
    let sources = Sources::new();
    let mut pipeline = ImportPipeline::new();
    pipeline.register_importer(Arc::new(TextureImporter::new()));
    (0..5).map(|slot| {
        let png = golden::source_png(slot);
        let path = sources.0.join(format!("slot-{slot}.png"));
        std::fs::write(&path, png).unwrap();
        let mut options = ImportOptions::default();
        let recipe = golden::recipe(slot);
        options.metadata.insert("mip_recipe".into(), recipe.metadata_value().unwrap());
        let srgb = slot == 0 || slot == 4;
        options.metadata.insert("srgb".into(), srgb.to_string());
        options.metadata.insert("format".into(), "rgba8".into());
        options.metadata.insert("generate_mipmaps".into(), "true".into());
        let cooked = pipeline.cook_as(AssetId::from_u64(55_000 + slot as u64), &path,
            &options, "xor-e55-independent-golden/1", 4096).unwrap();
        assert_eq!(&cooked.data[..8], b"XORTEX12");
        let payload = TexturePayload::decode(&cooked.data).unwrap();
        let provenance = TextureMipProvenance::v1(recipe).unwrap();
        assert_eq!(payload.mip_provenance, Some(provenance));
        assert_eq!(payload.srgb, srgb);
        assert_eq!(payload.mips.len(), golden::mip_chain(slot).len());
        for (level, (mip, expected)) in payload.mips.iter().zip(golden::mip_chain(slot)).enumerate() {
            assert_eq!([mip.width, mip.height], [expected.width, expected.height]);
            assert_eq!(mip.rgba8.as_ref(), expected.rgba8.as_ref(), "真实Cook slot{slot}/mip{level}");
        }
        let label = format!("e55-cook-slot{slot}");
        super::super::image::save(&label, "png", png);
        super::super::image::save(&label, "xortex12", &cooked.data);
        f::json(&label, serde_json::json!({"actual_cook_revision":cooked.version.get(),
            "actual_provenance_version":provenance.version(),"actual_recipe":format!("{:?}",provenance.recipe()),
            "actual_srgb":payload.srgb,"expected_source":"handwritten golden frozen before producer integration",
            "actual_mips":payload.mips.iter().map(|m|serde_json::json!({"extent":[m.width,m.height],"rgba8":m.rgba8})).collect::<Vec<_>>() }));
        RenderTextureAsset {
            key: golden::key(slot), revision: cooked.version.get(), srgb: payload.srgb,
            mip_provenance: payload.mip_provenance, cooked_bc7: payload.cooked_bc7,
            mips: payload.mips.into_iter().map(|m| RenderTextureMip {
                width:m.width, height:m.height, rgba8:m.rgba8,
            }).collect(),
        }
    }).collect()
}
