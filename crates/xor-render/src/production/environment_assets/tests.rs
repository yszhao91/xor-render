//! 规范内容、实际HDR导入/量化、身份碰撞与Arc共享合同。
use super::*;
use xor_asset::{EnvironmentImporter, EnvironmentPayload};
mod experiment;
mod identity;
mod preparation;
mod quantization;
fn asset(revision: u64, values: [[f32; 4]; 2]) -> RenderEnvironmentAsset {
    let payload =
        EnvironmentPayload::from_rgba32f(2, 1, values.to_vec().into(), Default::default()).unwrap();
    RenderEnvironmentAsset::from_payload("test-namespace", "sky", revision, payload).unwrap()
}
