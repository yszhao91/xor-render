//! v5显式描述/零预算与旧选择保持；无镜像编码器。
use super::*;
#[test]
fn sampler_v5_preserves_explicit_reset_aliases_and_pipeline_zero_budget() {
    let (mut assets, options) = fixture::package();
    let limits = RenderAssetPackageLimits::default();
    let old = encode_render_asset_package(&assets, &options, limits).unwrap();
    assert_eq!(
        u32::from_le_bytes(old.metadata()[8..12].try_into().unwrap()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    let descriptor = TextureSamplerDescriptor::from_codes([1, 2, 0, 4]).unwrap();
    assets.materials[0].textures.samplers.base_color = Some(descriptor);
    assets.material_instances[0]
        .overrides
        .textures
        .samplers
        .base_color = Some(Default::default());
    let mut config = options.renderer_config();
    config.scene_optional_pipeline_limit = 0;
    config.directional_shadow_mode = DirectionalShadowMode::Cascades4;
    config.material_texture_encoding = MaterialTextureEncodingPolicy::PreferBc7;
    // 新版本必须同时保留旧BC7、语义mip与级联配置，不能仅测新字段单独往返。
    let mut compressed = super::bc7::fixture::texture();
    compressed.key = "v5-bc7".into();
    compressed.mip_provenance = Some(
        xor_asset::TextureMipProvenance::v1(xor_asset::TextureMipRecipe::Color {
            alpha: xor_asset::TextureAlphaFilter::Independent,
        })
        .unwrap(),
    );
    let mut alias = compressed.clone();
    alias.key = "v5-bc7-alias".into();
    let compressed_index = assets.textures.len();
    assets.textures.extend([compressed, alias]);
    let options = RuntimeRenderOptions::new(config).unwrap();
    let encoded = encode_render_asset_package(&assets, &options, limits).unwrap();
    assert_eq!(
        u32::from_le_bytes(encoded.metadata()[8..12].try_into().unwrap()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    let loaded =
        decode_render_asset_package(encoded.metadata(), encoded.payload(), limits).unwrap();
    assert_eq!(loaded.options.renderer_config(), config);
    assert_eq!(loaded.assets.materials, assets.materials);
    assert_eq!(loaded.assets.material_instances, assets.material_instances);
    let chain = |index: usize| loaded.assets.textures[index].cooked_bc7.as_ref().unwrap();
    assert!(Arc::ptr_eq(
        chain(compressed_index),
        chain(compressed_index + 1)
    ));
    assert_eq!(
        loaded.assets.textures[compressed_index].mip_provenance,
        assets.textures[compressed_index].mip_provenance
    );
    assert_eq!(
        chain(compressed_index).mips,
        assets.textures[compressed_index]
            .cooked_bc7
            .as_ref()
            .unwrap()
            .mips
    );
    let repeated = encode_render_asset_package(&loaded.assets, &loaded.options, limits).unwrap();
    assert_eq!(repeated.metadata(), encoded.metadata());
    assert_eq!(repeated.payload(), encoded.payload());
    assert!(Arc::ptr_eq(
        &loaded.assets.meshes[0].vertices,
        &loaded.assets.meshes[1].vertices
    ));
    let library = CompiledMaterialLibrary::compile(&loaded.assets);
    assert!(library.issues().is_empty());
    assert_eq!(
        library.get("i").unwrap().textures.samplers.base_color,
        Some(Default::default())
    );
    // 无资产v5配置恰为179B，旧v1-4由原合同继续覆盖。
    let empty =
        encode_render_asset_package(&RenderAssetSnapshot::default(), &options, limits).unwrap();
    assert_eq!(empty.metadata().len(), 344);
    let needle = [1, 1, 2, 0, 4, 0, 0, 0, 0];
    let positions = encoded
        .metadata()
        .windows(needle.len())
        .enumerate()
        .filter_map(|(i, b)| (b == needle).then_some(i))
        .collect::<Vec<_>>();
    assert_eq!(positions.len(), 1, "准确定位作者base sampler与后四槽None");
    for (offset, value) in [(0, 2), (1, 3), (2, 3), (3, 2), (4, 6)] {
        let mut invalid = encoded.metadata().to_vec();
        invalid[positions[0] + offset] = value;
        assert!(decode_render_asset_package(&invalid, encoded.payload(), limits).is_err());
    }
}
