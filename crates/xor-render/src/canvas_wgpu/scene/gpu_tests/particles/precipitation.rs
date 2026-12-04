//! 对实际透明雨滴检验每像素历史拒绝，现有 GPU 发射器的蒙版仍须保留。
use super::*;

#[test]
#[ignore = "真实GPU：降水的颜色、TAA蒙版和不同MSAA样本数共用世界几何"]
fn precipitation_coverage_is_local_and_preserves_other_particles() {
    let context = super::super::shared_surface::fixture::context(false);
    for samples in [SceneMsaaMode::Disabled, SceneMsaaMode::Msaa4x] {
        let capture = |rain: f32| {
            let mut renderer = fixture::renderer(&context, samples);
            let mut scene = fixture::scene();
            scene.environment.mode = EnvironmentMode::Preview;
            scene.environment.atmosphere = Some(crate::canvas_scene::CanvasAtmosphere {
                rain,
                ..Default::default()
            });
            renderer.set_scene(&scene);
            let pending = fixture::encode(&mut renderer, &context, 0.);
            context.submit_frame(pending.frame.finish()).unwrap();
            super::super::target_budget::support::read(
                &pending.reactive,
                1,
                context.device(),
                context.queue(),
            )
        };
        let dry = capture(0.);
        let rain = capture(1.);
        assert!(dry.iter().zip(&rain).all(|(a, b)| a <= b));
        assert!(dry.iter().zip(&rain).any(|(a, b)| *a == 0 && *b != 0));
        assert!(rain.contains(&0), "晴空像素应继续使用时间历史");
    }
}
