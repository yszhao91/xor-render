//! 大clip名字只在唯一payload owner首遇计费，保持原包字符串联合额度。
use super::*;
pub(super) fn data(
    assets: &RenderAssetSnapshot,
    limits: Limits,
    strings: &mut u64,
) -> Result<(), Error> {
    let mut seen = HashSet::new();
    for animation in assets
        .meshes
        .iter()
        .filter_map(|mesh| mesh.animation.as_ref())
    {
        let identity = std::sync::Arc::as_ptr(animation) as usize;
        seen.try_reserve(1).map_err(|_| Error::AllocationFailed)?;
        if seen.insert(identity) {
            for clip in &animation.source.clips {
                text(&clip.name, limits, strings)?;
            }
        }
    }
    Ok(())
}
