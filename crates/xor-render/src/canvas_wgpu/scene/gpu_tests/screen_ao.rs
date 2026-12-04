//! 真实空间AO输入/间接作用/原生资源寿命；首层能力不宣称成熟画质或性能。
mod fixture;
mod lifecycle;
use crate::production::{ProductionPass, SceneMsaaMode, ScreenAoMode};
use fixture::*;
#[test]
#[ignore = "真实GPU：SSAO原Surface与滤波、间接作用、CAD/默认保真、旧BG/NoRender/取消和预算拒绝"]
fn e81_screen_ao_actual_surface_indirect_and_owned_lifecycle() {
    let context = super::scene_msaa::fixture::context();
    for samples in [SceneMsaaMode::Disabled, SceneMsaaMode::Msaa4x] {
        let (source, assets) = fixture::scene(false);
        let mut enabled = renderer(
            &context,
            &source,
            &assets,
            config(samples, ScreenAoMode::Ssao, u64::MAX),
        );
        let mut disabled = renderer(
            &context,
            &source,
            &assets,
            config(samples, ScreenAoMode::Disabled, u64::MAX),
        );
        let views = fixture::requests(&source, [128, 64]);
        let on = encode(&mut enabled, &context, [128, 64], &views)
            .unwrap()
            .submit(&context);
        let off = encode(&mut disabled, &context, [128, 64], &views)
            .unwrap()
            .submit(&context);
        let targets = enabled.scene.targets.as_ref().unwrap();
        let raw = targets
            .screen_ao_allocation(super::super::targets::AttachmentRole::ScreenAoRaw)
            .unwrap();
        let filtered = targets
            .screen_ao_allocation(super::super::targets::AttachmentRole::ScreenAoFiltered)
            .unwrap();
        assert_eq!(raw.lease().bytes() + filtered.lease().bytes(), 2 * 128 * 64);
        assert_eq!(raw.texture().sample_count(), 1);
        assert_eq!(filtered.texture().sample_count(), 1);
        let raw_bytes = super::target_budget::support::read(
            raw.texture(),
            1,
            context.device(),
            context.queue(),
        );
        let ao = super::target_budget::support::read(
            filtered.texture(),
            1,
            context.device(),
            context.queue(),
        );
        // 原件先保存再断言，失败亦保留真正生产者和滤波结果。
        super::image::save(
            &format!("e81-ao-{}-raw", samples.sample_count()),
            "r8",
            &raw_bytes,
        );
        super::image::save(&format!("e81-ao-{}", samples.sample_count()), "r8", &ao);
        super::image::save(
            &format!("e81-ao-{}", samples.sample_count()),
            "rgba16f",
            &on.hdr,
        );
        assert!(
            raw_bytes
                .iter()
                .enumerate()
                .any(|(i, v)| i % 128 < 64 && *v < 250),
            "真实raised cube必须遮蔽附近平面，不能白fallback"
        );
        assert!(
            ao.iter()
                .enumerate()
                .filter(|(i, _)| i % 128 >= 64)
                .all(|(_, v)| *v == 255),
            "CAD atlas必须清1且不积AO"
        );
        assert_eq!(
            region(&on.hdr, [128, 64], 64, 128),
            region(&off.hdr, [128, 64], 64, 128),
            "CAD完整HDR仍走原参照"
        );
        assert_ne!(
            region(&on.hdr, [128, 64], 0, 64),
            region(&off.hdr, [128, 64], 0, 64),
            "实际Preview间接光必须受AO影响"
        );
        let passes = enabled.scene.graph.passes();
        let slot = |kind| passes.iter().position(|p| *p == kind).unwrap();
        assert!(slot(ProductionPass::ScreenSurfaceResolve) < slot(ProductionPass::ScreenAo));
        assert!(slot(ProductionPass::ScreenAoFilter) < slot(ProductionPass::HdrForward));
        assert!(!disabled.scene.targets.as_ref().unwrap().screen_ao_enabled());
        // 环境关闭后只有真实direct+emission；AO不能后处理压暗整个HDR。
        let (direct, _) = fixture::scene(true);
        let views = fixture::requests(&direct, [128, 64]);
        enabled.set_scene(&direct);
        disabled.set_scene(&direct);
        let a = encode(&mut enabled, &context, [128, 64], &views)
            .unwrap()
            .submit(&context);
        let b = encode(&mut disabled, &context, [128, 64], &views)
            .unwrap()
            .submit(&context);
        assert_eq!(a.hdr, b.hdr, "直接光与自发光逐字节不受空间AO影响");
        assert!(
            a.hdr
                .as_chunks::<8>()
                .0
                .iter()
                .any(|p| p[..6].iter().any(|v| *v != 0)),
            "不能空HDR掩盖direct/emission作用域"
        );
    }
    lifecycle::run(&context);
}
