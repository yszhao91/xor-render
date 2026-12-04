//! 一项真实GPU闭包：独立双轴GGX参考、三槽、实际E/Charlie与最后owner。
use super::normal_moments::{capture, oracle};
use super::*;
use crate::{
    canvas_scene::EnvironmentMode,
    production::{RenderAssetSnapshot, SceneMsaaMode, SpecularAaMode},
};
use std::sync::Arc;
use xor_gpu::GpuContext;
mod consumers;
mod fixture;
mod lifecycle;
mod numerics;
const EXTENT: [u32; 2] = [48, 48];
#[test]
#[ignore = "真实GPU；Root唯一集中执行，不以Naga/截图亮度证明品质或性能"]
fn e80_surface_layers_actual_anisotropy_sheen_consumers_and_atomic_owners() {
    let context = super::shared_surface::fixture::context(false);
    // 同一真实生产结果供各消费者复用，证据文件保持只追加且不重复烹饪。
    let payload = super::normal_moments::producer::cook(false);
    numerics::check(&context, &payload);
    consumers::check(&context, &payload);
    lifecycle::check(&context, &payload);
    let attributes = super::shared_surface::fixture::context(true);
    consumers::attributes(&attributes, &payload);
    let weak = super::shared_surface::fixture::context_with_sampled_limit(false, 12);
    consumers::weak(&weak, &payload);
}
