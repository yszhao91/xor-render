//! E39真实生产分帧环境：旧active、完整发布、Copy重放与Cook取消分离。
use super::*;
use crate::production::{
    EnvironmentDiagnostics, EnvironmentRequestStatus, EnvironmentUpdatePolicy, RenderAssetSnapshot,
    RenderEnvironmentAsset,
};

mod lifetime;
mod modes;
mod quality;
mod scalars;
mod source_replay;
mod support;
mod transactions;
