//! v10只新增模式准入；复用真实Importer与原完整资产夹具，不另造图片codec。
use super::*;
#[path = "footprint/rejection.rs"]
mod rejection;
#[path = "footprint/roundtrip.rs"]
mod roundtrip;
