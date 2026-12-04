//! v11环境尾目录；像素与原HDR元数据复用唯一asset XORENV01。
mod assembly;
mod validation;
use super::super::{
    RenderAssetPackageError as Error,
    banks::{BlobKind, BlobRecord, SourceBanks},
    error::add,
    io::{Reader, Writer, vector},
};
use crate::production::RenderEnvironmentAsset;

pub(in crate::production::asset_package) use assembly::into_assets;
pub(in crate::production::asset_package) use validation::validate_all;
pub(in crate::production::asset_package) struct WireEnvironment {
    namespace: String,
    key: String,
    revision: u64,
    content_id: [u8; 32],
    bank: u32,
}
pub(in crate::production::asset_package) fn read(
    r: &mut Reader<'_>,
    records: &[BlobRecord],
    used: &mut [bool],
    asset_count: u64,
) -> Result<Vec<WireEnvironment>, Error> {
    let n = r.count("环境目录数", r.limits.max_asset_records, 52)?;
    let mut total = asset_count;
    add(
        "资产总数",
        &mut total,
        n as u64,
        r.limits.max_asset_records.into(),
    )?;
    let mut output = vector(n)?;
    for _ in 0..n {
        let namespace = r.string()?;
        let key = r.string()?;
        let revision = r.u64()?;
        let content_id = r.take(32)?.try_into().unwrap();
        let bank = r.u32()?;
        super::reference(records, used, bank, BlobKind::Environment)?;
        output.push(WireEnvironment {
            namespace,
            key,
            revision,
            content_id,
            bank,
        });
    }
    Ok(output)
}
pub(in crate::production::asset_package) fn write(
    w: &mut Writer,
    sources: &[RenderEnvironmentAsset],
    banks: &SourceBanks<'_>,
) -> Result<(), Error> {
    w.u32(u32::try_from(sources.len()).map_err(|_| Error::AllocationFailed)?)?;
    for source in sources {
        w.string(source.namespace())?;
        w.string(source.key())?;
        w.u64(source.revision())?;
        w.bytes(&source.content_id())?;
        w.u32(banks.environment(source)?)?;
    }
    Ok(())
}
