//! 真实主图的单样本和多样本透明开口必须保留水下背景，公开粗糙度不能泄漏内部标记。
use super::*;
use crate::production::ScreenAoMode;

#[test]
#[ignore = "真实GPU：共享深度与透射混合像素，含原始粗糙度、前后景与复用"]
fn glass_shared_depth_preserves_background_and_public_surface() {
    let context = super::super::scene_msaa::fixture::context();
    for samples in [SceneMsaaMode::Disabled, SceneMsaaMode::Msaa4x] {
        let (scene, assets) = fixture::data();
        let mut config = fixture::config(samples, SpecularAaMode::Disabled);
        let mut reference = fixture::renderer(&context, &scene, &assets, config);
        config.screen_ao = ScreenAoMode::Ssao;
        let mut shared = fixture::renderer(&context, &scene, &assets, config);
        let mut request = fixture::request();
        request.auxiliary_outputs.depth = true;
        let requests = [request];
        // 环境关闭，自发光背景不应随间接遮蔽变化。比较全画面包括多样本边界。
        let before = capture::draw(
            &mut reference,
            &context,
            &requests,
            &format!("depth-reference-{}", samples.sample_count()),
        );
        let after = capture::draw(
            &mut shared,
            &context,
            &requests,
            &format!("depth-reuse-{}", samples.sample_count()),
        );
        assert!(shared.scene.targets.as_ref().unwrap().screen_ao_enabled());
        assert!(
            shared
                .scene
                .graph
                .auxiliary_outputs_layout()
                .shared_main_depth
        );
        assert!(shared.scene.glass.active);
        // 比较实际编码后的 HDR 原图，不把线性反射率当作附件值。
        let mut background = scene.clone();
        background.objects.remove(0);
        reference.set_scene(&background);
        let bare = capture::draw(
            &mut reference,
            &context,
            &requests,
            &format!("depth-bare-{}", samples.sample_count()),
        );
        assert!(capture::center(&bare.hdr)[2] > 0.0);
        assert_eq!(capture::center(&after.hdr), capture::center(&bare.hdr));
        assert!(capture::center(&after.normal)[3] > 0.03);
        capture::equal(&before, &after);
        let mut opaque = scene.clone();
        opaque.objects[0].material.inline_surface.transmission = None;
        shared.set_scene(&opaque);
        let blocked = capture::draw(
            &mut shared,
            &context,
            &requests,
            &format!("depth-opaque-{}", samples.sample_count()),
        );
        assert_ne!(blocked.hdr, after.hdr);
        shared.set_scene(&scene);
        let again = capture::draw(
            &mut shared,
            &context,
            &requests,
            &format!("depth-restored-{}", samples.sample_count()),
        );
        capture::equal(&after, &again);
    }
}
