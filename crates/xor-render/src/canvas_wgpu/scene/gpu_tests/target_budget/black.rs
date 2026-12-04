//! 关闭Bloom仍验证实际FS源纹理，而非依赖零强度遮蔽错误内容。
use super::{support::*, *};

#[test]
#[ignore = "真实GPU：Bloomoff四分配、共享8B透明黑及非零生产HDR匹配旧全尺寸数值路径"]
fn disabled_bloom_uses_one_black_allocation_without_changing_production_quality() {
    let (device, queue) = device(false);
    let seed = uniform_capacity(&device);
    let scene = super::super::texture_uploads::scene();
    let assets = super::super::texture_uploads::assets([180, 30, 20, 255], 1, [37, 19]);
    let mut renderer = renderer(&device, &scene, &assets, 49164 + seed);
    let actual = encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    let targets = renderer.scene.targets.as_ref().unwrap();
    let shadow = renderer.scene.shadow_families.family_for_view(0);
    assert_eq!(
        (targets.width, targets.height, shadow.resolution),
        (64, 64, 1)
    );
    assert_eq!(targets.logical_bytes(), 49160);
    assert_eq!(targets.resource_count(), 3);
    assert!(targets.bloom_fallback_shared());
    assert_eq!(targets.bloom_a.texture(), targets.bloom_b.texture());
    assert_eq!(
        targets.bloom_a.texture().size(),
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        }
    );
    assert_eq!(
        targets.bloom_a.texture().format(),
        wgpu::TextureFormat::Rgba16Float
    );
    assert_eq!(
        targets.hdr.texture().format(),
        wgpu::TextureFormat::Rgba16Float
    );
    assert_eq!(
        targets.depth.texture().format(),
        wgpu::TextureFormat::Depth32Float
    );
    assert_eq!(
        shadow.view.texture().size(),
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        }
    );
    let handles = target_handles(&renderer);
    assert_eq!(
        distinct_texture_count(&handles),
        4,
        "必须检查实际Texture身份，不能只信自报计数"
    );
    let diagnostics = renderer.diagnostics().frame_target_memory;
    assert!(
        diagnostics.recorded,
        "缺失字段默认值不能冒充本帧已采集的附件容量"
    );
    assert_eq!(diagnostics.current_capacity_bytes, 49164 + seed);
    assert_eq!(diagnostics.live_capacity_bytes, 49164 + seed);
    assert_eq!(diagnostics.retained_capacity_bytes, 0);
    assert_eq!(diagnostics.resource_count, 4);
    assert!(diagnostics.bloom_fallback_shared);
    super::probe::assert_black(&super::probe::black_bytes(&renderer, &device, &queue));
    compare(
        "target-black-production",
        &actual,
        &fresh(&device, &queue, &scene, &assets, [64, 64]),
    );

    // 旧专项保持全尺寸Bloom视图，仅用作图像质量参考；不用于预算/寿命证明。
    let legacy = super::super::hdr_probe::capture(&renderer, &device, &queue, config(49164 + seed));
    assert_eq!(actual.hdr, legacy.hdr);
    assert_eq!(actual.output, legacy.final_image);
    assert_zero_intensity_equation(&actual);
    let before = target_handles(&renderer);
    for _ in 0..4 {
        let steady = encode(&mut renderer, &device, &queue, [64, 64])
            .unwrap()
            .submit(&device, &queue);
        assert_eq!(steady, actual);
        assert_eq!(target_handles(&renderer), before);
        assert_eq!(renderer.scene.target_budget.used_bytes(), 49164 + seed);
        assert_eq!(
            renderer
                .diagnostics()
                .frame_target_memory
                .retained_capacity_bytes,
            0
        );
    }
}

// 独立f64旧零强度方程：HDR还原1/64→ACES→sRGB量化；不调用生产Shader数学。
fn assert_zero_intensity_equation(capture: &Capture) {
    for (index, pixel) in capture.hdr.as_chunks::<8>().0.iter().enumerate() {
        for axis in 0..3 {
            let offset = axis * 2;
            let hdr = super::super::hdr_probe::half(u16::from_le_bytes([
                pixel[offset],
                pixel[offset + 1],
            ]));
            let value = hdr * 64.0;
            let mapped = ((value * (2.51 * value + 0.03)) / (value * (2.43 * value + 0.59) + 0.14))
                .clamp(0.0, 1.0);
            let srgb = if mapped <= 0.0031308 {
                mapped * 12.92
            } else {
                1.055 * mapped.powf(1.0 / 2.4) - 0.055
            };
            let expected = (srgb * 255.0).round() as u8;
            assert!(
                capture.output[index * 4 + axis].abs_diff(expected) <= 1,
                "旧零强度公式像素{index}轴{axis}偏差"
            );
        }
        assert_eq!(capture.output[index * 4 + 3], 255);
    }
}

#[test]
#[ignore = "真实GPU：首帧全部/部分取消及延迟顺序提交后黑纹理首次正权重采样透明零"]
fn first_black_sampling_survives_cancelled_and_delayed_production_commands() {
    let (device, queue) = device(false);
    let seed = uniform_capacity(&device);
    let scene = super::super::texture_uploads::scene();
    let assets = super::super::texture_uploads::assets([30, 20, 180, 255], 1, [37, 19]);
    let expected = fresh(&device, &queue, &scene, &assets, [64, 64]);
    for mode in ["all", "partial", "delayed"] {
        let mut renderer = renderer(&device, &scene, &assets, 49164 + seed);
        let first = encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
        let handles = target_handles(&renderer);
        let actual = if mode == "all" {
            drop(first);
            // 在任何生产命令submit之前，以非零权重真正sample首次未初始化black。
            super::probe::assert_black(&super::probe::black_bytes(&renderer, &device, &queue));
            encode(&mut renderer, &device, &queue, [64, 64])
                .unwrap()
                .submit(&device, &queue)
        } else {
            let second = encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
            if mode == "partial" {
                drop(first);
            } else {
                // 两帧已延迟编码，按原编码顺序提交；所有回读均是各自独立输出。
                assert_eq!(first.submit(&device, &queue), expected);
            }
            second.submit(&device, &queue)
        };
        assert_eq!(
            target_handles(&renderer),
            handles,
            "恢复不能无理由换附件版本"
        );
        assert_eq!(renderer.scene.target_budget.used_bytes(), 49164 + seed);
        super::probe::assert_black(&super::probe::black_bytes(&renderer, &device, &queue));
        compare(&format!("target-black-cancel-{mode}"), &actual, &expected);
    }
}
