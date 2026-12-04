//! 唯一bank只prepare一次；alias仅附新身份而不重建half或复制metadata。
use super::super::super::banks::DecodedBanks;
use super::*;
use std::collections::HashMap;
pub(in crate::production::asset_package) fn into_assets(
    sources: Vec<WireEnvironment>,
    banks: &mut DecodedBanks,
) -> Result<Vec<RenderEnvironmentAsset>, Error> {
    let mut output = vector(sources.len())?;
    let mut prepared: HashMap<u32, RenderEnvironmentAsset> = HashMap::new();
    prepared
        .try_reserve(sources.len())
        .map_err(|_| Error::AllocationFailed)?;
    for source in sources {
        let asset = if let Some(original) = prepared.get(&source.bank) {
            original.with_identity(source.namespace, source.key.clone(), source.revision)
        } else {
            let payload = banks.take_environment(source.bank)?;
            RenderEnvironmentAsset::from_payload(
                source.namespace,
                source.key.clone(),
                source.revision,
                payload,
            )
        }
        .map_err(|e| Error::invalid("环境", &source.key, e))?;
        prepared.entry(source.bank).or_insert_with(|| asset.clone());
        output.push(asset);
    }
    Ok(output)
}
