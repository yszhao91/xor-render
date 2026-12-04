use super::super::{
    RenderAssetPackageError as Error,
    io::{Reader, Writer, vector},
};
use crate::production::{RenderMeshLodChain, RenderMeshLodLevel};
pub(in crate::production::asset_package) fn read(
    r: &mut Reader<'_>,
) -> Result<RenderMeshLodChain, Error> {
    let base_mesh_key = r.string()?;
    let base_revision = r.u64()?;
    let revision = r.u64()?;
    let n = r.level_count()?;
    let mut levels = vector(n)?;
    for _ in 0..n {
        levels.push(RenderMeshLodLevel {
            mesh_key: r.string()?,
            revision: r.u64()?,
            geometric_error_local: r.f32()?,
        });
    }
    Ok(RenderMeshLodChain {
        base_mesh_key,
        base_revision,
        revision,
        levels,
    })
}
pub(in crate::production::asset_package) fn write(
    w: &mut Writer,
    chain: &RenderMeshLodChain,
) -> Result<(), Error> {
    w.string(&chain.base_mesh_key)?;
    w.u64(chain.base_revision)?;
    w.u64(chain.revision)?;
    w.u32(chain.levels.len() as u32)?;
    for level in &chain.levels {
        w.string(&level.mesh_key)?;
        w.u64(level.revision)?;
        w.f32(level.geometric_error_local)?;
    }
    Ok(())
}
