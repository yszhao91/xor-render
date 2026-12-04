//! 真正Bloom和1024²阴影附件的逐纹理oracle、三版本差1B拒绝与同质量图像。
use super::{support::*, *};
mod descriptors;
use descriptors::check_descriptors;

#[test]
#[ignore = "真实GPU：Bloomon/Low五张实际附件独立计费，旧版本持有导致差1B拒绝后释放重试"]
fn enabled_bloom_and_real_shadow_targets_match_descriptors_budget_and_fresh_quality() {
    let (device, queue) = device(false);
    let fixed = uniform_capacity(&device) + 4 * 1024 * 1024;
    let sizes = [[37, 19], [41, 23], [43, 29]];
    let bytes = sizes.map(oracle);
    assert_eq!(bytes, [19_684, 26_404, 34_916]);
    let quota = fixed + bytes.iter().sum::<u64>() - 1;

    let mut scene = super::super::texture_uploads::scene();
    scene.objects[0].cast_shadows = true;
    scene.lights[0].intensity = 80_000.0;
    let assets = super::super::texture_uploads::assets([255; 4], 1, [37, 19]);
    let mut renderer = quality_renderer(&device, &scene, &assets, quota);
    let (first, glow) = encode_quality(&mut renderer, &device, &queue, sizes[0]).unwrap();
    check_descriptors(&renderer, &device, sizes[0], bytes[0], bytes[0]);
    assert_quality_passes(&renderer);
    let shadow = renderer.scene.shadow_families.family_for_view(0);
    let shadow_owner = (shadow.view.texture().clone(), shadow.lease.clone());
    let first = first.submit(&device, &queue);
    assert_glow("target-quality-37-glow", &glow, &device, &queue);
    compare(
        "target-quality-37",
        &first,
        &quality_fresh(&device, &queue, &scene, &assets, sizes[0]),
    );
    drop(renderer.upload_pool.begin(&device).unwrap());

    let (held, held_glow) = encode_quality(&mut renderer, &device, &queue, sizes[0]).unwrap();
    let held_command = held.encoder.finish();
    let (second, glow) = encode_quality(&mut renderer, &device, &queue, sizes[1]).unwrap();
    check_descriptors(&renderer, &device, sizes[1], bytes[1], bytes[0] + bytes[1]);
    assert_quality_passes(&renderer);
    let shadow = renderer.scene.shadow_families.family_for_view(0);
    assert_eq!(
        shadow.view.texture(),
        &shadow_owner.0,
        "主图resize须复用同一阴影族"
    );
    assert!(shadow.lease.same_allocation(&shadow_owner.1));
    let second = second.submit(&device, &queue);
    assert_glow("target-quality-41-glow", &glow, &device, &queue);
    compare(
        "target-quality-41",
        &second,
        &quality_fresh(&device, &queue, &scene, &assets, sizes[1]),
    );
    drop(renderer.upload_pool.begin(&device).unwrap());
    assert_eq!(
        renderer.scene.target_budget.used_bytes(),
        fixed + bytes[0] + bytes[1]
    );
    let handles = target_handles(&renderer);
    let bindings = target_bindings(&renderer);
    assert!(matches!(encode(&mut renderer, &device, &queue, sizes[2]),
        Err(CanvasRenderError::GpuResourceBudgetExceeded {
            resource: "生产帧附件", requested_bytes, reserved_bytes, max_bytes,
        }) if requested_bytes == bytes[2] && reserved_bytes == fixed + bytes[0] + bytes[1]
            && max_bytes == quota && requested_bytes + reserved_bytes - max_bytes == 1));
    assert_eq!(target_handles(&renderer), handles);
    assert_eq!(target_bindings(&renderer), bindings);
    assert_eq!(
        renderer.scene.target_budget.used_bytes(),
        fixed + bytes[0] + bytes[1]
    );
    drop((handles, bindings));
    // 更早37帧此后只取消；禁止在已经提交的41帧之后晚提交旧实际绘制。
    drop(held_command);
    drop((held.output, held.hdr, held_glow));
    assert_eq!(renderer.scene.target_budget.used_bytes(), fixed + bytes[1]);
    let (retry, glow) = encode_quality(&mut renderer, &device, &queue, sizes[2]).unwrap();
    assert_quality_passes(&renderer);
    let actual = retry.submit(&device, &queue);
    assert_glow("target-quality-43-glow", &glow, &device, &queue);
    compare(
        "target-quality-retry-43",
        &actual,
        &quality_fresh(&device, &queue, &scene, &assets, sizes[2]),
    );
    drop(renderer.upload_pool.begin(&device).unwrap());
    check_descriptors(&renderer, &device, sizes[2], bytes[2], bytes[2]);
}

// 每张纹理分别列尺寸和每texel字节；不调用产品layout算法生成预期值。
fn oracle([width, height]: [u32; 2]) -> u64 {
    [
        (width, height, 8_u64),
        (width, height, 4),
        (width, height, 8),
        (width, height, 8),
    ]
    .into_iter()
    .map(|(w, h, size)| u64::from(w) * u64::from(h) * size)
    .sum()
}

fn quality_renderer(
    device: &wgpu::Device,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    quota: u64,
) -> WgpuCanvasRenderer {
    let mut config = config(quota);
    config.shadow_quality = ShadowQuality::Low;
    config.bloom.enabled = true;
    // 低阈值使本小fixture能实际检查非零Bloom，不靠Tonemap掩盖空Pass。
    config.bloom.threshold = 0.01;
    config.bloom.knee = 0.005;
    config.bloom.intensity = 0.4;
    let mut renderer = WgpuCanvasRenderer::with_config(device, FORMAT, 1, config);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    renderer
}

fn encode_quality(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    extent: [u32; 2],
) -> Result<(Pending, wgpu::Texture), CanvasRenderError> {
    let mut frame = encode(renderer, device, queue, extent)?;
    let targets = renderer.scene.targets.as_ref().unwrap();
    let glow = super::probe::draw(device, &mut frame.encoder, &targets.bloom_a, extent, false);
    Ok((frame, glow))
}

fn quality_fresh(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    extent: [u32; 2],
) -> Capture {
    let mut renderer = quality_renderer(device, scene, assets, 1024 * 1024 * 1024);
    encode(&mut renderer, device, queue, extent)
        .unwrap()
        .submit(device, queue)
}

fn assert_quality_passes(renderer: &WgpuCanvasRenderer) {
    let diagnostics = renderer.diagnostics();
    assert!(diagnostics.shadow_casters > 0);
    for pass in [
        ProductionPass::ShadowMap,
        ProductionPass::BloomExtract,
        ProductionPass::BloomBlurHorizontal,
        ProductionPass::BloomBlurVertical,
    ] {
        let timing = diagnostics
            .cpu_pass_timings
            .iter()
            .find(|timing| timing.pass == pass)
            .expect("开启的生产阴影/Bloom阶段必须实际编码并统计");
        assert!(timing.work.draw_calls > 0);
        if pass == ProductionPass::ShadowMap {
            assert!(timing.work.indexed_draw_calls > 0);
        }
    }
}

fn assert_glow(label: &str, texture: &wgpu::Texture, device: &wgpu::Device, queue: &wgpu::Queue) {
    let bytes = read(texture, 8, device, queue);
    super::super::image::save(label, "rgba16f", &bytes);
    assert!(
        bytes
            .as_chunks::<8>()
            .0
            .iter()
            .any(|pixel| pixel[..6].iter().any(|byte| *byte != 0)),
        "生产Bloom最终纹理须有真实非零RGB"
    );
    for component in bytes.as_chunks::<2>().0 {
        let value = super::super::hdr_probe::half(u16::from_le_bytes(*component));
        assert!(value.is_finite() && value >= 0.0);
    }
}
