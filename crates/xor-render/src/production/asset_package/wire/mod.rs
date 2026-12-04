//! v1明确字段顺序；不借Rust/serde内存布局和GPU padding。
mod clearcoat;
mod coordinates;
pub(super) mod environments;
pub(super) mod geometry;
mod glass;
pub(super) mod lightmaps;
pub(super) mod lod;
pub(super) mod material;
pub(super) mod material_program;
pub(super) mod normal_moments;
pub(super) mod options;
mod provenance;
mod samplers;
mod specular;
pub(super) mod surface;
pub(super) mod texture;
pub(super) mod texture_bc7;

use super::{
    RenderAssetPackageError as Error,
    banks::{BlobKind, BlobRecord},
};
fn reference<'a>(
    records: &'a [BlobRecord],
    used: &mut [bool],
    id: u32,
    kind: BlobKind,
) -> Result<&'a BlobRecord, Error> {
    let record = records
        .get(id as usize)
        .filter(|r| r.kind == kind)
        .ok_or_else(|| Error::invalid("bank引用", "", "类型错误或ID越界"))?;
    used[id as usize] = true;
    Ok(record)
}

mod anisotropy;
mod sheen;

pub(super) mod terrain;
pub(super) mod terrain_preflight;

pub(super) mod terrain_control;
