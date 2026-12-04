use super::super::{
    RenderAssetPackageError as Error, RenderAssetPackageStats as Stats,
    error::{add, limit},
    io::{Reader, Writer, vector},
};
use crate::production::RenderMeshVertex;
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub(in crate::production::asset_package) enum BlobKind {
    Vertex = 1,
    Index = 2,
    Bytes = 3,
    Uv1 = 4,
    NormalMoments = 5,
    Environment = 6,
    Animation = 7,
    Lightmap = 8,
    Heightfield = 9,
    TerrainControl = 10,
}
impl BlobKind {
    pub fn wire_stride(self) -> u64 {
        match self {
            Self::Vertex => 48,
            Self::Index => 4,
            Self::Bytes
            | Self::NormalMoments
            | Self::Environment
            | Self::Animation
            | Self::Lightmap
            | Self::Heightfield
            | Self::TerrainControl => 1,
            Self::Uv1 => 8,
        }
    }
    pub fn decoded_stride(self) -> u64 {
        match self {
            Self::Vertex => std::mem::size_of::<RenderMeshVertex>() as u64,
            Self::Index => 4,
            Self::Bytes => 1,
            Self::Uv1 => 8,
            // 统计不能以wire字节估算decoded；唯一inspect返回真实两面字节。
            Self::NormalMoments
            | Self::Environment
            | Self::Animation
            | Self::Lightmap
            | Self::Heightfield
            | Self::TerrainControl => 0,
        }
    }
}
pub(in crate::production::asset_package) struct BlobRecord {
    pub kind: BlobKind,
    pub count: u64,
    pub offset: u64,
    pub length: u64,
    pub hash: [u8; 32],
    pub maximum_index: Option<u32>,
    pub environment_content: Option<[u8; 32]>,
}
impl BlobRecord {
    pub fn slice<'a>(&self, payload: &'a [u8]) -> Result<&'a [u8], Error> {
        let start = usize::try_from(self.offset).map_err(|_| Error::AllocationFailed)?;
        let end = self
            .offset
            .checked_add(self.length)
            .and_then(|e| usize::try_from(e).ok())
            .ok_or_else(|| Error::invalid("bank", "", "地址溢出"))?;
        payload
            .get(start..end)
            .ok_or_else(|| Error::invalid("bank", "", "载荷越界"))
    }
}
pub(in crate::production::asset_package) fn write_records(
    writer: &mut Writer,
    records: &[BlobRecord],
) -> Result<(), Error> {
    for r in records {
        writer.u8(r.kind as u8)?;
        writer.u64(r.count)?;
        writer.u64(r.offset)?;
        writer.u64(r.length)?;
        writer.bytes(&r.hash)?;
    }
    Ok(())
}

#[path = "records/reading.rs"]
mod reading;
pub(in crate::production::asset_package) use reading::read_records;
