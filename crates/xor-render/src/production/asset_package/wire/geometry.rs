use super::super::{
    RenderAssetPackageError as Error,
    banks::{BlobKind, BlobRecord, DecodedBanks, SourceBanks},
    io::{Reader, Writer, vector},
};
use crate::production::{RenderMeshAsset, RenderPrimitiveBinding, RenderSubmesh};

pub(in crate::production::asset_package) struct WireSubmesh {
    pub primitive: RenderPrimitiveBinding,
    pub edge: Option<u32>,
    pub start: u32,
    pub count: u32,
    pub slot: u32,
    pub material: Option<String>,
    pub uv1_available: bool,
    pub tangent_tex_coord: u32,
    pub volume_transform: Option<xor_asset::ModelVolumeTransform>,
}
pub(in crate::production::asset_package) struct WireMesh {
    pub key: String,
    pub revision: u64,
    pub vertex: u32,
    pub index: u32,
    pub uv1: Option<u32>,
    pub submeshes: Vec<WireSubmesh>,
    pub animation: Option<u32>,
}
pub(in crate::production::asset_package) fn read(
    r: &mut Reader<'_>,
    records: &[BlobRecord],
    used: &mut [bool],
) -> Result<WireMesh, Error> {
    let key = r.string()?;
    let revision = r.u64()?;
    let vertex = r.u32()?;
    let index = r.u32()?;
    let uv1 = if r.boolean()? { Some(r.u32()?) } else { None };
    let animation = if r.boolean()? {
        let id = r.u32()?;
        super::reference(records, used, id, BlobKind::Animation)?;
        Some(id)
    } else {
        None
    };
    let v = super::reference(records, used, vertex, BlobKind::Vertex)?;
    let i = super::reference(records, used, index, BlobKind::Index)?;
    if v.count == 0
        || v.count > u32::MAX.into()
        || i.count == 0
        || i.count > u32::MAX.into()
        || !i.count.is_multiple_of(3)
        || i.maximum_index.is_some_and(|m| u64::from(m) >= v.count)
    {
        return Err(Error::invalid("网格", &key, "顶点/三角索引容量或地址无效"));
    }
    if let Some(id) = uv1 {
        if super::reference(records, used, id, BlobKind::Uv1)?.count != v.count {
            return Err(Error::invalid("UV1", &key, "顶点配对数量不同"));
        }
    }
    let n = r.submesh_count()?;
    if n == 0 {
        return Err(Error::invalid("网格", &key, "没有子网格"));
    }
    let mut submeshes = vector(n)?;
    let mut expected_start = 0u32;
    for _ in 0..n {
        let edge = if r.boolean()? { Some(r.u32()?) } else { None };
        if let Some(id) = edge {
            let e = super::reference(records, used, id, BlobKind::Index)?;
            if e.count > u32::MAX.into()
                || !e.count.is_multiple_of(2)
                || e.maximum_index.is_some_and(|m| u64::from(m) >= v.count)
            {
                return Err(Error::invalid("网格", &key, "显式边越界或拓扑无效"));
            }
        }
        let start = r.u32()?;
        let count = r.u32()?;
        let slot = r.u32()?;
        let material = r.optional_string()?;
        let uv1_available = r.boolean()?;
        let tangent_tex_coord = { r.u32()? };
        let volume_transform = { super::surface::optional(r, super::glass::read_metric)? };
        let primitive = contours::read(r)?;
        if tangent_tex_coord > 1
            || uv1_available && uv1.is_none()
            || tangent_tex_coord == 1 && !uv1_available
        {
            return Err(Error::invalid("UV1", &key, "基元资格或切线basis无效"));
        }
        let end = start
            .checked_add(count)
            .ok_or_else(|| Error::invalid("网格", &key, "子网格溢出"))?;
        if start != expected_start
            || count == 0
            || !count.is_multiple_of(3)
            || u64::from(end) > i.count
        {
            return Err(Error::invalid("网格", &key, "子网格不连续或未覆盖三角形"));
        }
        expected_start = end;
        submeshes.push(WireSubmesh {
            primitive,
            edge,
            start,
            count,
            slot,
            material,
            uv1_available,
            tangent_tex_coord,
            volume_transform,
        });
    }
    if u64::from(expected_start) != i.count {
        return Err(Error::invalid("网格", &key, "子网格未完整覆盖"));
    }
    Ok(WireMesh {
        key,
        revision,
        vertex,
        index,
        uv1,
        submeshes,
        animation,
    })
}
#[path = "geometry/assembly.rs"]
mod assembly;
#[path = "geometry/encoding.rs"]
mod encoding;
pub(in crate::production::asset_package) use encoding::write;

#[path = "geometry/contours.rs"]
mod contours;
