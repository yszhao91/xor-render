//! 全部高度/fine语义与联合模板峰值在typed bank大Arc之前借字节检查。
use super::super::{
    RenderAssetPackageError as Error, RenderAssetPackageLimits as Limits,
    banks::{BlobKind, BlobRecord},
};
use super::{geometry::WireMesh, terrain::WireTerrain};
use crate::production::{RenderTerrainGridAsset, terrain::borrowed};
pub(in crate::production::asset_package) fn validate(
    grids: &[WireTerrain],
    meshes: &[WireMesh],
    records: &[BlobRecord],
    payload: &[u8],
    limits: Limits,
    retained: u64,
) -> Result<(), Error> {
    let mut joint = retained
        .checked_add(payload.len() as u64)
        .ok_or(Error::AllocationFailed)?;
    for g in grids {
        let invalid = |e: &str| Error::invalid("地形", &g.key, e);
        let mesh = meshes
            .iter()
            .find(|m| m.key == g.key)
            .ok_or_else(|| invalid("fine mesh不存在"))?;
        let source = xor_asset::probe_heightfield_payload(
            records[g.bank as usize].slice(payload)?,
            super::super::banks::terrain_budget::codec_limits(limits, 0),
        )
        .map_err(|e| invalid(&e.to_string()))?;
        let bound = RenderTerrainGridAsset::derived_bound(source.width, source.height, g.settings)
            .map_err(|e| invalid(&e.to_string()))?;
        let c = g.settings.chunk_cells;
        let cols = (source.width - 1) / c;
        let count = u64::from(cols) * u64::from((source.height - 1) / c);
        if mesh.revision != g.mesh_revision
            || mesh.uv1.is_some()
            || mesh.animation.is_some()
            || mesh.submeshes.len() as u64 != count
        {
            return Err(invalid("fine目录/修订失配"));
        }
        let v = &records[mesh.vertex as usize];
        let ib = &records[mesh.index as usize];
        if v.kind != BlobKind::Vertex || ib.kind != BlobKind::Index {
            return Err(invalid("fine银行类型失配"));
        }
        borrowed::validate_vertex_bytes(&source, g.size, v.slice(payload)?)
            .map_err(|e| invalid(&e.to_string()))?;
        borrowed::validate_triangle_bytes(
            source.width,
            source.height,
            g.settings,
            ib.slice(payload)?,
        )
        .map_err(|e| invalid(&e.to_string()))?;
        for (i, p) in mesh.submeshes.iter().enumerate() {
            if p.start != i as u32 * c * c * 6
                || p.count != c * c * 6
                || p.slot != 0
                || p.material.is_some()
                || p.uv1_available
                || p.tangent_tex_coord != 0
                || p.volume_transform.is_some()
            {
                return Err(invalid("fine子目录元数据失配"));
            }
            let edge = p.edge.ok_or_else(|| invalid("精确边缺失"))?;
            let origin = [i as u32 % cols * c, i as u32 / cols * c];
            borrowed::validate_edge_bytes(
                source.width,
                origin,
                c,
                records[edge as usize].slice(payload)?,
            )
            .map_err(|e| invalid(&e.to_string()))?;
        }
        joint = joint
            .checked_add(bound.checked_mul(2).ok_or(Error::AllocationFailed)?)
            .ok_or(Error::AllocationFailed)?;
        if joint > limits.max_decoded_payload_bytes {
            return Err(invalid("所有bank/wire与地形模板转换联合峰值超额"));
        }
    }
    Ok(())
}
