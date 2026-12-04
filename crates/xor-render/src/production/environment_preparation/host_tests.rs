//! 小真实两Arc资产的HOST合同；这些CPU测试不替代后台服务/Canvas/GPU实测。
use super::{
    memory::{HostMemory, HostMemoryError},
    retirement::OwnerRegistry,
};
use crate::production::{EnvironmentAssetKey, RenderEnvironmentAsset};
use std::sync::{Arc, Barrier};
use xor_asset::EnvironmentPayload;
use xor_job::Job;

fn asset() -> RenderEnvironmentAsset {
    let payload =
        EnvironmentPayload::from_rgba32f(2, 1, vec![[1.0; 4]; 2].into(), Default::default())
            .unwrap();
    RenderEnvironmentAsset::from_payload("host", "same", 1, payload).unwrap()
}
fn resident() -> u64 {
    let key = EnvironmentAssetKey {
        namespace: "host".into(),
        key: "same".into(),
    };
    HostMemory::resident_bytes(2, 32, HostMemory::identity_bytes(&key).unwrap()).unwrap()
}
fn managed(memory: &HostMemory, registry: &OwnerRegistry) -> RenderEnvironmentAsset {
    registry
        .try_reserve_owner()
        .unwrap()
        .unwrap()
        .finish(
            asset(),
            memory.reserve(resident() + 100).unwrap(),
            resident(),
        )
        .unwrap()
}

mod account;
mod identity;
mod owners;
