use super::Bc7Mip;
use sha2::{Digest, Sha256};
use xor_base::XorResult;

/// 作者摘要包含色彩语义、目录与每层原 RGBA8 字节；只借用作者链。
pub fn author_digest<'a>(
    srgb: bool,
    mips: impl IntoIterator<Item = (u32, u32, &'a [u8])>,
) -> XorResult<[u8; 32]> {
    let mips = super::validation::author_slices(mips)?;
    let mut hash = Sha256::new();
    hash.update(b"XOR-TEXTURE-AUTHOR/1\0");
    hash.update([u8::from(srgb)]);
    hash.update((mips.len() as u32).to_le_bytes());
    for (width, height, bytes) in mips {
        hash.update(width.to_le_bytes());
        hash.update(height.to_le_bytes());
        hash.update((bytes.len() as u64).to_le_bytes());
        hash.update(bytes);
    }
    Ok(hash.finalize().into())
}

/// 块摘要与源版本无循环依赖；只覆盖确实生成的派生目录及块内容。
pub fn encoded_payload_digest(mips: &[Bc7Mip]) -> XorResult<[u8; 32]> {
    encoded_payload_digest_from_mips(mips.iter().map(|m| (m.width, m.height, m.blocks.as_ref())))
}

/// 块载荷解析在创建 Arc 前使用的借用摘要；格式与已持有链完全同源。
pub fn encoded_payload_digest_from_mips<'a>(
    mips: impl IntoIterator<Item = (u32, u32, &'a [u8])>,
) -> XorResult<[u8; 32]> {
    let mut borrowed = Vec::with_capacity(32);
    for mip in mips {
        if borrowed.len() == 32 {
            return Err(xor_base::XorError::message("BC7 mip 数量超过 32"));
        }
        borrowed.push(mip);
    }
    super::validation::check_chain(borrowed.iter().map(|(w, h, b)| (*w, *h, b.len())), true)?;
    let mut hash = Sha256::new();
    hash.update(b"XOR-BC7-PAYLOAD/1\0");
    hash.update((borrowed.len() as u32).to_le_bytes());
    for (width, height, blocks) in borrowed {
        hash.update(width.to_le_bytes());
        hash.update(height.to_le_bytes());
        hash.update((blocks.len() as u64).to_le_bytes());
        hash.update(blocks);
    }
    Ok(hash.finalize().into())
}
