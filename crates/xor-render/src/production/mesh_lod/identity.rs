//! 链的规范字节身份；只哈希小型作者描述，不重复扫描网格几何。
use super::{RenderMeshLodChain, RenderMeshLodValidationError as Error};
use sha2::{Digest, Sha256};
use std::collections::HashMap;

impl RenderMeshLodChain {
    /// 内容身份覆盖层顺序、引用修订、误差原始位码及原网格修订；链自身 revision 是版本键。
    pub fn content_id(&self) -> [u8; 32] {
        let mut hash = Sha256::new();
        hash.update(b"xor-render-mesh-lod-v1\0");
        string(&mut hash, &self.base_mesh_key);
        hash.update(self.base_revision.to_le_bytes());
        hash.update((self.levels.len() as u64).to_le_bytes());
        for level in &self.levels {
            string(&mut hash, &level.mesh_key);
            hash.update(level.revision.to_le_bytes());
            hash.update(level.geometric_error_local.to_bits().to_le_bytes());
        }
        hash.finalize().into()
    }
}

/// 在接受新权威 snapshot 前检查；同一版本只允许相同内容，无失败后部分接受。
pub fn validate_lod_chain_identities(
    previous: &[RenderMeshLodChain],
    next: &[RenderMeshLodChain],
) -> Result<(), Error> {
    let mut identities = HashMap::new();
    for chain in previous.iter().chain(next) {
        chain.validate()?;
        let identity = (chain.base_mesh_key.as_str(), chain.revision);
        let content = chain.content_id();
        if let Some(old) = identities.insert(identity, content) {
            if old != content {
                return Err(Error::RevisionCollision);
            }
        }
    }
    Ok(())
}

fn string(hash: &mut Sha256, value: &str) {
    hash.update((value.len() as u64).to_le_bytes());
    hash.update(value.as_bytes());
}
