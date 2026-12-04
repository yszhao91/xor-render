//! 实际有限足迹/粗糙度消费者；独立相位黄金，不拿未收敛GGX图作质量门。
use super::normal_moments::{capture, fixture, oracle as half};
use super::*;
use crate::{
    canvas_scene::CanvasProjection,
    production::{RenderAssetSnapshot, SceneMsaaMode, SpecularAaMode, TextureUvTransform},
};
use std::sync::Arc;
use xor_gpu::GpuContext;
mod data;
mod oracle;
mod sampling_probe;
mod values;
const EXTENT: [u32; 2] = [32, 32];

fn json(label: &str, value: serde_json::Value) {
    super::image::save(label, "json", &serde_json::to_vec_pretty(&value).unwrap());
}

#[test]
#[ignore = "实际GPU；Root统一验收一次，不据有限核正确性宣称品质/FPS提升"]
fn production_normal_footprint_preserves_sampling_domain_and_actual_roughness() {
    let payload = data::cook();
    let context = super::shared_surface::fixture::context(false);
    values::direct(&context, &payload);
    values::compatibility(&context, &payload);
    values::visible_tail(&context, &payload);
    let attributes = super::shared_surface::fixture::context(true);
    values::attributes(&attributes, &payload);
    json(
        "e73-scope",
        serde_json::json!({
            "kernel":"固定4×4 midpoint，实际normal sampler与子Grad；真实单位方向相对原中心弦长平方",
            "physical_domain":"两轴完整level0足迹<=4texel，超域几何回退；不重建被裁掉源",
            "quality":"未测收敛GGX积分/专业场景品质，不复用原混叠8×为golden",
            "performance":"未测FPS；有效像素16次实际新增normal fetch，新增Texture容量0"
        }),
    );
}
