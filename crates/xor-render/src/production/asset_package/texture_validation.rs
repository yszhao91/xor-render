//! 冷作者身份去重，避免共享大链被不同纹理键反复哈希。
use super::{RenderAssetPackageError as Error, io::vector};
use crate::production::RenderTextureAsset;
use std::{collections::HashSet, sync::Arc};

type AuthorIdentity = (usize, bool, Vec<(u32, u32, usize, usize)>);
#[derive(Default)]
pub(super) struct TextureValidationCache(HashSet<AuthorIdentity>);
impl TextureValidationCache {
    pub fn validate(&mut self, texture: &RenderTextureAsset) -> Result<(), Error> {
        texture
            .validate_mip_provenance()
            .map_err(|e| Error::invalid("纹理mip来源", &texture.key, e))?;
        if let Some(chain) = &texture.cooked_bc7 {
            let mut mips = vector(texture.mips.len())?;
            for m in &texture.mips {
                mips.push((
                    m.width,
                    m.height,
                    Arc::as_ptr(&m.rgba8).cast::<u8>() as usize,
                    m.rgba8.len(),
                ));
            }
            let key = (Arc::as_ptr(chain) as usize, texture.srgb, mips);
            if !self.0.contains(&key) {
                chain
                    .validate_against_author(
                        texture.srgb,
                        texture
                            .mips
                            .iter()
                            .map(|m| (m.width, m.height, m.rgba8.as_ref())),
                    )
                    .map_err(|e| Error::invalid("BC7", &texture.key, e))?;
                self.0.try_reserve(1).map_err(|_| Error::AllocationFailed)?;
                self.0.insert(key);
            }
        }
        texture
            .validate_author()
            .map_err(|e| Error::invalid("纹理", &texture.key, e))
    }
}
