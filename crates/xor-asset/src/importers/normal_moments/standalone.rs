//! 运行包ByteBank复用的唯一矩codec；原13尾段和独立容器共用相同读写逻辑。
use super::{codec::BorrowedChain, NormalMomentChain};
use crate::importers::texture_payload::codec::reader::Cursor;
use crate::{TextureMipBuildLimits, TextureMipProvenance};
use xor_base::{XorError, XorResult};
const MAGIC: &[u8; 8] = b"XORMOM01";
impl NormalMomentChain {
    /// 独立ByteBank实际编码容量，含8B魔数，不扫描纹理字节。
    pub fn encoded_byte_len(&self) -> XorResult<u64> {
        self.encoded_len()?
            .checked_add(8)
            .filter(|n| *n <= 1 << 30)
            .ok_or_else(|| XorError::message("法线矩独立wire容量超限"))
    }
    /// 严格验证后fallible编码；没有第二份矩数学或codec权威。
    pub fn encode(&self) -> XorResult<Vec<u8>> {
        self.validate()?;
        let length = usize::try_from(self.encoded_byte_len()?)
            .map_err(|_| XorError::message("法线矩wire超过地址范围"))?;
        let mut output = Vec::new();
        output
            .try_reserve_exact(length)
            .map_err(|e| XorError::message(format!("法线矩wire分配失败:{e}")))?;
        output.extend_from_slice(MAGIC);
        super::codec::write_into(&mut output, self);
        debug_assert_eq!(output.len(), length);
        Ok(output)
    }
    /// 全部借slice数值/目录/摘要预检，返回精确两plane逻辑bytes，不建大Arc。
    pub fn inspect_encoded(bytes: &[u8]) -> XorResult<u64> {
        plan(bytes)?.logical_bytes()
    }
    /// 运行包在全ByteBank分配前关联同作者；先全借用拒绝坏配对。
    pub fn validate_encoded_against_author<'a>(
        bytes: &[u8],
        srgb: bool,
        recipe: Option<TextureMipProvenance>,
        author: impl IntoIterator<Item = (u32, u32, &'a [u8])>,
    ) -> XorResult<u64> {
        let borrowed = plan(bytes)?;
        borrowed.against_author(srgb, recipe, author)?;
        borrowed.logical_bytes()
    }
    /// 完整borrowed准入和严格EOF后一次构建owned链，默认原working额度不增。
    pub fn decode(bytes: &[u8]) -> XorResult<Self> {
        let borrowed = plan(bytes)?;
        check_decode_peak(bytes.len() as u64, borrowed.max_copy_bytes())?;
        borrowed.into_owned()
    }
}
fn plan(bytes: &[u8]) -> XorResult<BorrowedChain<'_>> {
    if bytes.len() as u64 > 1 << 30 {
        return Err(XorError::message("法线矩独立wire超过1GiB"));
    }
    let mut cursor = Cursor::new(bytes);
    if cursor.take(8)? != MAGIC {
        return Err(XorError::message("法线矩独立wire魔数未知"));
    }
    let chain = super::codec::read_unpaired(&mut cursor)?;
    if cursor.remaining() != 0 {
        return Err(XorError::message("法线矩独立wire含未识别尾部"));
    }
    Ok(chain)
}
pub(in crate::importers) fn check_decode_peak(
    encoded_bytes: u64,
    max_copy_bytes: u64,
) -> XorResult<()> {
    let peak = encoded_bytes
        .checked_mul(2)
        .and_then(|n| n.checked_add(max_copy_bytes))
        .and_then(|n| n.checked_add(4096))
        .ok_or_else(|| XorError::message("法线矩decode容量溢出"))?;
    if peak > TextureMipBuildLimits::default().max_working_bytes {
        return Err(XorError::message("法线矩decode全活容量超过原working预算"));
    }
    Ok(())
}
