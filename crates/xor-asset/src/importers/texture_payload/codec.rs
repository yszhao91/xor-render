//! 明确分派10/11/12；新来源标签不重解释旧布局。
use super::{TextureMipPayload, TexturePayload};
use crate::importers::texture_bc7::{byte_len, check_chain, Bc7Mip, CookedBc7Chain, MAX_BYTES};
use crate::TextureMipProvenance;
use std::sync::Arc;
use xor_base::{XorError, XorResult};
mod read_plan;
pub(in crate::importers) mod reader;
mod writer;
use reader::Cursor;
const LEGACY: &[u8; 8] = b"XORTEX10";
const BC7: &[u8; 8] = b"XORTEX11";
const QUALITY: &[u8; 8] = b"XORTEX12";
const MOMENTS: &[u8; 8] = b"XORTEX13";
impl TexturePayload {
    /// None来源保持历史10/11字节；Some来源使用12显式optional标签。
    pub fn encode(&self) -> XorResult<Vec<u8>> {
        writer::encode(self)
    }
    /// 借用完整目录和摘要预检成功后，才创建实际大Arc。
    pub fn decode(bytes: &[u8]) -> XorResult<Self> {
        read_plan::decode(bytes)
    }
    /// 冷容器先联合预检全部blob；复用原borrowed目录/摘要，不先分配大Arc。
    pub fn validate_encoded(bytes: &[u8]) -> XorResult<()> {
        read_plan::validate_encoded(bytes)
    }
    /// 复用完整借用预检读取真实配方；不为模型/角色校验复制大像素Arc。
    pub fn encoded_mip_provenance(bytes: &[u8]) -> XorResult<Option<TextureMipProvenance>> {
        read_plan::encoded_mip_provenance(bytes)
    }
}
