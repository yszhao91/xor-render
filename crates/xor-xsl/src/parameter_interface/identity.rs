//! 摘要只描述规范数据，不创建缓存或另一个程序所有者。
use super::MaterialParameterInterface;
use sha2::{Digest, Sha256};

impl MaterialParameterInterface {
    /// 只覆盖name/type/order，用于核对当前cell布局；不能单独替代程序身份。
    pub fn layout_digest(&self) -> [u8; 32] {
        let mut hash = Sha256::new();
        hash.update(b"xor-material-parameter-layout/1\0");
        hash.update((self.declarations().len() as u32).to_le_bytes());
        for declaration in self.declarations() {
            hash.update((declaration.name().len() as u32).to_le_bytes());
            hash.update(declaration.name().as_bytes());
            hash.update([declaration.value_type().identity_tag()]);
        }
        hash.finalize().into()
    }
    /// 包含typed defaults的完整规范接口摘要；后续唯一artifact/program摘要须包含它。
    /// 不哈希Rust内存padding，不隐式合并-0与+0，不承诺默认编辑免重编。
    pub fn canonical_digest(&self) -> [u8; 32] {
        let mut hash = Sha256::new();
        hash.update(b"xor-material-parameter-interface/1\0");
        hash.update(self.layout_digest());
        for cell in self.default_cells() {
            for word in cell {
                hash.update(word.to_le_bytes());
            }
        }
        hash.finalize().into()
    }
}
