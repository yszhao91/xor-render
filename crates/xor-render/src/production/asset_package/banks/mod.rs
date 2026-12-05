//! typed载荷目录；身份只在冷编码使用，文件中仅保存稳定目录ID。
pub(super) mod animation;
pub(super) mod control_budget;
mod decoded;
mod environment_budget;
pub(super) mod lightmap_budget;
mod records;
mod source;
pub(super) mod terrain_budget;
pub(super) use decoded::DecodedBanks;
pub(super) use records::{BlobKind, BlobRecord, read_records, write_records};
pub(super) use source::SourceBanks;
