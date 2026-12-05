//! V29高度源配对，独立kind9；旧normal/lightmap/animation编号一字节不改。
use super::super::{
    RenderAssetPackageError as Error, RenderAssetPackageLimits as Limits,
    banks::{BlobKind, BlobRecord, DecodedBanks, SourceBanks},
    error::add,
    io::{Reader, Writer, vector},
};
use crate::production::{RenderMeshAsset, RenderTerrainGridAsset, TerrainGridSettings};
#[derive(Clone)]
pub(in crate::production::asset_package) struct WireTerrain {
    pub(super) key: String,
    pub(super) mesh_revision: u64,
    pub(super) revision: u64,
    pub(super) bank: u32,
    pub(super) size: [f32; 3],
    pub(super) settings: TerrainGridSettings,
}
pub(in crate::production::asset_package) fn write(
    w: &mut Writer,
    grids: &[RenderTerrainGridAsset],
    banks: &SourceBanks<'_>,
) -> Result<(), Error> {
    w.u32(grids.len() as u32)?;
    for g in grids {
        w.string(g.mesh_key())?;
        w.u64(g.mesh_revision())?;
        w.u64(g.revision())?;
        w.u32(banks.heightfield(g.source())?)?;
        for f in g.size() {
            w.f32(f)?;
        }
        w.u32(g.settings().chunk_cells)?;
        w.f32(g.settings().pixel_error)?;
    }
    Ok(())
}
pub(in crate::production::asset_package) fn read(
    r: &mut Reader<'_>,
    records: &[BlobRecord],
    used: &mut [bool],
    assets: u64,
) -> Result<Vec<WireTerrain>, Error> {
    let n = r.count("地形目录", r.limits.max_asset_records, 40)?;
    let mut total = assets;
    add(
        "资产总数",
        &mut total,
        n as u64,
        r.limits.max_asset_records.into(),
    )?;
    let mut result = vector(n)?;
    let mut keys = std::collections::HashSet::new();
    keys.try_reserve(n).map_err(|_| Error::AllocationFailed)?;
    for _ in 0..n {
        let g = WireTerrain {
            key: r.string()?,
            mesh_revision: r.u64()?,
            revision: r.u64()?,
            bank: r.u32()?,
            size: [r.f32()?, r.f32()?, r.f32()?],
            settings: TerrainGridSettings {
                chunk_cells: r.u32()?,
                pixel_error: r.f32()?,
            },
        };
        super::reference(records, used, g.bank, BlobKind::Heightfield)?;
        g.settings
            .validate()
            .map_err(|e| Error::invalid("地形", &g.key, e))?;
        if g.key.trim().is_empty()
            || g.mesh_revision != g.revision
            || g.revision == 0
            || g.size.iter().any(|v| !v.is_finite() || *v <= 0.)
            || !keys.insert(g.key.clone())
        {
            return Err(Error::invalid("地形", &g.key, "来源修订/尺寸/重复身份无效"));
        }
        result.push(g);
    }
    Ok(result)
}
pub(in crate::production::asset_package) fn into_assets(
    grids: Vec<WireTerrain>,
    banks: &DecodedBanks,
    meshes: &[RenderMeshAsset],
    limits: Limits,
) -> Result<Vec<RenderTerrainGridAsset>, Error> {
    let mut result = vector(grids.len())?;
    let mut retained = 0u64;
    for g in grids {
        let source = banks.heightfield(g.bank)?;
        let mesh = meshes
            .iter()
            .find(|m| m.key == g.key)
            .ok_or_else(|| Error::invalid("地形", &g.key, "fine资产缺失"))?;
        let pair = RenderTerrainGridAsset::from_validated_mesh(
            mesh,
            source,
            g.size,
            g.settings,
            limits.max_decoded_payload_bytes.saturating_sub(retained),
        )
        .map_err(|e| Error::invalid("地形", &g.key, e))?;
        add(
            "地形冷保留容量",
            &mut retained,
            pair.working_bytes(),
            limits.max_decoded_payload_bytes,
        )?;
        result.push(pair);
    }
    Ok(result)
}
