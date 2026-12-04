//! V29仍写原高度/fine bank；相对派生模板共享不改变wire或GPU展开地址。
use super::*;
use xor_asset::{HeightfieldLimits, HeightfieldPayload};

fn fixture() -> RenderAssetSnapshot {
    let mut values = (0..153)
        .map(|i| (i as f32 * 0.31).sin())
        .collect::<Vec<_>>();
    values[0] = -0.0;
    let source = Arc::new(
        HeightfieldPayload::from_heights(17, 9, values.into(), HeightfieldLimits::default())
            .unwrap(),
    );
    let settings = TerrainGridSettings {
        chunk_cells: 8,
        pixel_error: 2.0,
    };
    let (mesh, grid) = RenderTerrainGridAsset::from_heightfield(
        "terrain:package".into(),
        7,
        source.clone(),
        [16.0, 2.0, 8.0],
        settings,
        16 << 20,
    )
    .unwrap();
    let mut alias_mesh = mesh.clone();
    alias_mesh.key = "terrain:alias".into();
    let alias_grid = RenderTerrainGridAsset::from_validated_mesh(
        &alias_mesh,
        source,
        grid.size(),
        settings,
        16 << 20,
    )
    .unwrap();
    RenderAssetSnapshot {
        meshes: vec![mesh, alias_mesh],
        terrain_grids: vec![grid, alias_grid],
        ..Default::default()
    }
}

#[test]
fn terrain_package_preserves_source_bits_aliases_fine_mesh_and_complete_expanded_topology() {
    let assets = fixture();
    let limits = RenderAssetPackageLimits::default();
    let options = RuntimeRenderOptions::default();
    let encoded = encode_render_asset_package(&assets, &options, limits).unwrap();
    let loaded =
        decode_render_asset_package(encoded.metadata(), encoded.payload(), limits).unwrap();
    assert_eq!(
        loaded.package_version,
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    assert_eq!(encoded.stats().heightfield_bank_count, 1);
    assert_eq!(loaded.stats.heightfield_bank_count, 1);
    assert_eq!(loaded.stats, encoded.stats());
    assert!(Arc::ptr_eq(
        &loaded.assets.meshes[0].vertices,
        &loaded.assets.meshes[1].vertices
    ));
    assert!(Arc::ptr_eq(
        loaded.assets.terrain_grids[0].source(),
        loaded.assets.terrain_grids[1].source()
    ));
    for (old, new) in assets
        .terrain_grids
        .iter()
        .zip(&loaded.assets.terrain_grids)
    {
        assert_eq!(old.mesh_key(), new.mesh_key());
        assert_eq!(old.settings(), new.settings());
        assert_eq!(old.source().source_digest(), new.source().source_digest());
        assert_eq!(
            old.source()
                .heights()
                .iter()
                .map(|v| v.to_bits())
                .collect::<Vec<_>>(),
            new.source()
                .heights()
                .iter()
                .map(|v| v.to_bits())
                .collect::<Vec<_>>(),
        );
        assert_eq!(
            old.expanded_indices().collect::<Vec<_>>(),
            new.expanded_indices().collect::<Vec<_>>()
        );
        assert_eq!(old.coarse_templates(), new.coarse_templates());
    }
    assert_eq!(
        loaded.assets.terrain_grids[0].source().heights()[0].to_bits(),
        (-0.0_f32).to_bits()
    );
    for (old, new) in assets.meshes.iter().zip(&loaded.assets.meshes) {
        assert_eq!(old.indices, new.indices);
        assert_eq!(old.submeshes, new.submeshes);
        for (a, b) in old.vertices.iter().zip(new.vertices.iter()) {
            let bits = |v: &RenderMeshVertex| {
                v.position
                    .iter()
                    .chain(&v.normal)
                    .chain(&v.uv)
                    .chain(&v.tangent)
                    .map(|x| x.to_bits())
                    .collect::<Vec<_>>()
            };
            assert_eq!(bits(a), bits(b));
        }
    }
    let again = encode_render_asset_package(&loaded.assets, &loaded.options, limits).unwrap();
    assert_eq!(again.metadata(), encoded.metadata());
    assert_eq!(again.payload(), encoded.payload());
    assert_eq!(again.metadata_sha256(), encoded.metadata_sha256());
    assert_eq!(again.payload_sha256(), encoded.payload_sha256());
}

#[test]
fn real_terrain_encoding_peak_rejects_one_byte_short_without_raising_old_limits() {
    let assets = fixture();
    let limits = RenderAssetPackageLimits::default();
    let options = RuntimeRenderOptions::default();
    let encoded = encode_render_asset_package(&assets, &options, limits).unwrap();
    let stats = encoded.stats();
    let height = assets.terrain_grids[0].source().logical_bytes();
    let peak = stats.decoded_unique_payload_bytes
        + stats.payload_bytes
        + encoded.metadata.capacity() as u64
        + height
        + 48;
    let error = encode_render_asset_package(
        &assets,
        &options,
        RenderAssetPackageLimits {
            max_decoded_payload_bytes: peak - 1,
            ..limits
        },
    )
    .unwrap_err()
    .to_string();
    assert!(
        error.contains("高度源"),
        "必须抵达真正联合编码阶段：{error}"
    );
    for term in ["D=", "W=", "M=", "H=", "header=48B", "peak=", "limit="] {
        assert!(error.contains(term), "失败必须有真实分项：{error}");
    }
    assert!(
        encode_render_asset_package(
            &assets,
            &options,
            RenderAssetPackageLimits {
                max_decoded_payload_bytes: 0,
                ..limits
            }
        )
        .is_err()
    );
    assert_eq!(limits.max_decoded_payload_bytes, 1 << 30);
    assert_eq!(limits.max_payload_bytes, 1 << 30);
    assert_eq!(
        assets.terrain_grids[0].source().heights()[0].to_bits(),
        (-0.0_f32).to_bits()
    );
}
