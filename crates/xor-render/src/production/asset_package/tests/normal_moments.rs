//! v9以真实Importer侧载验证唯一codec、owner身份和借用准入。
use super::*;
#[path = "normal_moments/compatibility.rs"]
mod compatibility;
#[path = "normal_moments/fixture.rs"]
mod fixture;
#[path = "normal_moments/rejection.rs"]
mod rejection;
#[path = "normal_moments/roundtrip.rs"]
mod roundtrip;

#[path = "normal_moments/footprint.rs"]
mod footprint;
