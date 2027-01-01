//! 真实空间AO输入/间接作用/原生资源寿命；首层能力不宣称成熟画质或性能。
mod fixture;
mod lifecycle;
mod tiled;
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

#[test]
#[ignore = "真实GPU：SSAO原生深度早拒与混合CAD保守清深度路径逐字节对照"]
fn shared_depth_matches_clear_for_mask_blend_visible_msaa_and_taa() {
    use crate::{
        canvas_scene::{CanvasAtmosphere, EnvironmentMode},
        production::TemporalAaMode,
    };
    let context = super::shared_surface::fixture::context(false);
    let (mut scene, assets) = super::shared_surface::fixture::scene_assets();
    scene.environment.mode = EnvironmentMode::Preview;
    scene.environment.atmosphere = Some(CanvasAtmosphere::default());
    let extent = [128, 64];
    let views = fixture::requests(&scene, extent);
    for (samples, visible, taa) in [
        (SceneMsaaMode::Disabled, false, TemporalAaMode::Disabled),
        (SceneMsaaMode::Msaa4x, true, TemporalAaMode::Disabled),
        (SceneMsaaMode::Msaa4x, true, TemporalAaMode::Taa),
    ] {
        let mut options = config(samples, ScreenAoMode::Ssao, u64::MAX);
        options.gpu_visibility = visible;
        options.temporal_aa = taa;
        let mut fast = renderer(&context, &scene, &assets, options);
        let mut control = renderer(&context, &scene, &assets, options);
        // 同一主视图加入另一个非重叠CAD视口，强制执行保守的全屏天空和完整深度重绘。
        let a = tracked_hdr(&mut fast, &context, extent, &views[..1]);
        let b = tracked_hdr(&mut control, &context, extent, &views);
        let targets = fast.scene.targets.as_ref().unwrap();
        let native = targets.auxiliary.as_ref().unwrap().views().depth_source;
        assert_eq!(native, &targets.depth);
        assert_eq!(native.texture().sample_count(), samples.sample_count());
        let pixels = region(&a, extent, 0, 64);
        assert!(pixels
            .as_chunks::<8>()
            .0
            .iter()
            .any(|v| v[..6].iter().any(|b| *b != 0)));
        assert_eq!(pixels, region(&b, extent, 0, 64), "{samples:?} {taa:?}");
    }
}

#[test]
#[ignore = "真实GPU：透射背景、天空与后方实体保真"]
fn late_sky_preserves_transmission_snapshot_and_opaque_background() {
    use crate::{
        canvas_scene::{CanvasAtmosphere, EnvironmentMode},
        production::TemporalAaMode,
    };
    let context = super::shared_surface::fixture::context(false);
    let (mut scene, assets) = super::glass_transmission::fixture::data();
    scene.environment.mode = EnvironmentMode::Preview;
    scene.environment.atmosphere = Some(CanvasAtmosphere::default());
    let extent = [128, 64];
    let views = fixture::requests(&scene, extent);
    for samples in [SceneMsaaMode::Disabled, SceneMsaaMode::Msaa4x] {
        let mut options = config(samples, ScreenAoMode::Ssao, u64::MAX);
        options.temporal_aa = TemporalAaMode::TaaSsil;
        let mut single = renderer(&context, &scene, &assets, options);
        let mut mixed = renderer(&context, &scene, &assets, options);
        let a = tracked_hdr(&mut single, &context, extent, &views[..1]);
        let b = tracked_hdr(&mut mixed, &context, extent, &views);
        assert!(single.scene.glass.active && mixed.scene.glass.active);
        let pixels = region(&a, extent, 0, 64);
        assert!(pixels
            .as_chunks::<8>()
            .0
            .iter()
            .any(|v| v[..6].iter().any(|b| *b != 0)));
        assert_eq!(pixels, region(&b, extent, 0, 64), "{samples:?}");
    }
}

#[test]
#[ignore = "真实GPU：奇数半宽高、时序候选、同机位全分辨率参照"]
fn cloud_trace_real_half_view_and_full_precision_reference() {
    use crate::{
        canvas_scene::{CanvasAtmosphere, CanvasProjection, EnvironmentMode},
        production::TemporalAaMode,
    };
    let context = super::shared_surface::fixture::context(false);
    let (mut scene, assets) = super::shared_surface::fixture::scene_assets();
    let camera = scene.camera.as_mut().unwrap();
    camera.projection = CanvasProjection::Perspective {
        vertical_fov_degrees: 52.,
        near: 0.1,
        far: 1000.,
    };
    camera.target = Some([0., 4., 0.]);
    scene.environment.mode = EnvironmentMode::Preview;
    scene.environment.atmosphere = Some(CanvasAtmosphere {
        cloud_coverage: 0.75,
        cloud_density: 0.6,
        ..Default::default()
    });
    let extent = [386, 131];
    let views = fixture::requests(&scene, extent);
    let mut options = config(SceneMsaaMode::Disabled, ScreenAoMode::Ssao, u64::MAX);
    options.temporal_aa = TemporalAaMode::TaaSsil;
    let mut fast = renderer(&context, &scene, &assets, options);
    let mut reference = renderer(&context, &scene, &assets, options);
    let mut views = views;
    for (index, traced) in [true, false, true, true].into_iter().enumerate() {
        // 第四帧本来应读取历史，切镜后必须立即恢复完整积分。
        if index == 3 {
            views[0].view_camera.as_mut().unwrap().cut_revision += 1;
        }
        let a = tracked_hdr(&mut fast, &context, extent, &views[..1]);
        let b = tracked_hdr(&mut reference, &context, extent, &views);
        let enabled = super::super::temporal::cloud_reconstruction();
        assert_eq!(
            fast.scene.temporal.cloud_reference(),
            enabled.then_some(traced)
        );
        assert_eq!(reference.scene.temporal.cloud_reference(), None);
        assert!(fast
            .scene
            .graph
            .passes()
            .contains(&ProductionPass::CloudTrace));
        assert!(!reference
            .scene
            .graph
            .passes()
            .contains(&ProductionPass::CloudTrace));
        let channel = |c: &[u8]| half::f16::from_bits(u16::from_le_bytes([c[0], c[1]])).to_f64();
        let mut signal = 0.;
        let mut error = 0.;
        for (x, y) in region(&a, extent, 0, 193)
            .as_chunks::<8>()
            .0
            .iter()
            .zip(region(&b, extent, 0, 193).as_chunks::<8>().0.iter())
        {
            assert_eq!(channel(&x[6..]), 1.);
            for i in [0, 2, 4] {
                let original = channel(&y[i..]);
                signal += original.abs();
                error += (channel(&x[i..]) - original).abs();
            }
        }
        eprintln!("cloud_trace HDR relative L1 {}", error / signal);
        assert!(signal > 0. && error > 0. && error < 0.04 * signal);
    }
}

/// 只有不透明物体时，没有风或透明物再编译末尾图来掩盖历史交换丢失的通道。
#[test]
#[ignore = "真实 GPU 连续帧，验证时域历史交换后仍先绘制和解析共享表面"]
fn temporal_rebuild_keeps_screen_ao_before_forward() {
    use crate::production::ProductionPass::{
        HdrForward, ScreenAo, ScreenAoFilter, ScreenSurfaceResolve,
    };
    let context = super::scene_msaa::fixture::context();
    let (scene, assets) = fixture::scene(false);
    let mut options = config(SceneMsaaMode::Disabled, ScreenAoMode::Ssao, u64::MAX);
    options.temporal_aa = crate::production::TemporalAaMode::Taa;
    let mut r = renderer(&context, &scene, &assets, options);
    let views = fixture::requests(&scene, [128, 64]);
    for frame in 0..4 {
        let hdr = tracked_hdr(&mut r, &context, [128, 64], &views[..1]);
        let passes = r.scene.graph.passes();
        let slot = |kind| {
            passes
                .iter()
                .position(|p| *p == kind)
                .unwrap_or_else(|| panic!("frame={frame} missing {kind:?} in {passes:?}"))
        };
        assert!(slot(ScreenSurfaceResolve) < slot(ScreenAo));
        assert!(slot(ScreenAo) < slot(ScreenAoFilter));
        assert!(slot(ScreenAoFilter) < slot(HdrForward));
        let pixels = region(&hdr, [128, 64], 0, 64);
        assert!(pixels
            .as_chunks::<8>()
            .0
            .iter()
            .any(|pixel| pixel[..6].iter().any(|&v| v != 0)));
    }
}
