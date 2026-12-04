//! 七项调试值来自实际主FS；独立f64数值参考，不替换生产Shader。
use super::*;
use crate::production::{
    BloomConfig, DebugViewMode as Mode, RenderAssetSnapshot, RenderTextureAsset, RenderTextureMip,
    SpatialAaMode, TemporalAaMode, TonemapOperator,
};
use std::sync::Arc;
use xor_gpu::GpuContext;
mod fixture;
mod verify;

#[test]
#[ignore = "真实GPU：Storage/Attrs七项主FS数据、独立数值、CAD/工具、旧owner/NoRender"]
fn e88_debug_views_actual_fragment_data_and_original_view_lifetime() {
    let mut first = Vec::new();
    for attributes in [false, true] {
        let context = if attributes {
            super::data_layers::fixture::context(true)
        } else {
            super::scene_msaa::fixture::context()
        };
        let (scene, assets) = fixture::data();
        let mut lit = fixture::renderer(&context, &scene, &assets, fixture::config(Mode::Lit));
        let original = fixture::draw(&mut lit, &context, &scene, false);
        let costs = lit.scene.target_budget.used_bytes();
        let mut explicit =
            fixture::renderer(&context, &scene, &assets, fixture::config(Mode::default()));
        let same = fixture::draw(&mut explicit, &context, &scene, false);
        assert_eq!(original.output, same.output, "默认与显式Lit同一真实输出");
        assert_eq!(original.hdr, same.hdr);
        for mode in Mode::ALL.into_iter().filter(|m| *m != Mode::Lit) {
            let mut actual = fixture::renderer(&context, &scene, &assets, fixture::config(mode));
            let frame = fixture::draw(&mut actual, &context, &scene, false);
            verify::center(mode, &frame, attributes);
            assert_eq!(
                actual.scene.target_budget.used_bytes(),
                costs,
                "debug不创建额外附件，原固定Post slab本就有16行"
            );
            if !attributes {
                first.push(frame.hdr.clone());
            } else {
                assert_eq!(
                    frame.hdr,
                    first[(mode as usize) - 1],
                    "两实际顶点入口完整HDR相等"
                );
            }

            let mut alternate = fixture::config(mode);
            alternate.exposure_ev = 6.;
            alternate.tonemap = TonemapOperator::Reinhard;
            alternate.bloom = BloomConfig {
                enabled: true,
                ..Default::default()
            };
            alternate.spatial_aa = SpatialAaMode::Fxaa;
            alternate.temporal_aa = TemporalAaMode::Taa;
            let mut bypass = fixture::renderer(&context, &scene, &assets, alternate);
            let ignored_effects = fixture::draw(&mut bypass, &context, &scene, false);
            assert_eq!(frame.hdr, ignored_effects.hdr, "数据不抖动、不加曝光或旧帧");
            assert_eq!(
                frame.output, ignored_effects.output,
                "数据绕过Bloom/ACES/Reinhard/FXAA"
            );

            let mixed = fixture::draw(&mut actual, &context, &scene, true);
            let reference = fixture::draw(&mut lit, &context, &scene, true);
            verify::cad(&mixed, &reference);
            let held = fixture::encode(&mut actual, &context, &scene, false).unwrap();
            let before = actual.scene.target_budget.used_bytes();
            let empty = super::scene_msaa::fixture::encode(
                &mut actual,
                &context,
                [64, 64],
                &[],
                1,
                true,
                false,
            )
            .unwrap();
            drop(empty); // 未提交取消不覆盖held命令的同版真实附件。
            assert_eq!(actual.scene.target_budget.used_bytes(), before);
            let old = held.submit(&context);
            assert_eq!(old.hdr, frame.hdr, "同renderer取消后旧真实编码仍能提交");
        }
        // Mask洞继续真实discard，不用材质调试颜色填补未覆盖背景。
        let mut masked = assets.clone();
        masked.textures[0].revision += 1;
        masked.textures[0].mips[0].rgba8 = vec![128, 64, 255, 0].into();
        let mut r = fixture::renderer(&context, &scene, &masked, fixture::config(Mode::Albedo));
        let mask = fixture::draw(&mut r, &context, &scene, false);
        assert_eq!(verify::rgb(&mask.hdr, [32, 32]), [0.; 3]);
        verify::tool_passthrough(&context, &scene, &assets);
    }
}
