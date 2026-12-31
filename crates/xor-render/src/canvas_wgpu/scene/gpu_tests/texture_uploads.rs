//! 纹理encoder Copy的奇数mip、跨块、取消重放及暂存压力真实GPU合同。
use super::*;
use crate::canvas_wgpu::uploads::FrameUploadPool;
use crate::production::{RenderTextureAsset, RenderTextureMip};
#[path = "texture_upload_io.rs"]
mod io;
#[path = "texture_replay.rs"]
mod replay;

#[test]
#[ignore = "真实GPU：RGBA8奇数mip跨非8B整除块，后续buffer写入与取消重放逐字节参考"]
fn rgba8_encoder_copy_replays_odd_mips_across_staging_chunks() {
    let (device, queue) = device_with_limits(
        false,
        Some(wgpu::Limits {
            max_buffer_size: 65540,
            ..Default::default()
        }),
    );
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("odd mip upload reference"),
        size: wgpu::Extent3d {
            width: 509,
            height: 257,
            depth_or_array_layers: 1,
        },
        mip_level_count: 9,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let mips = (0..9)
        .map(|level| {
            let width = (509_u32 >> level).max(1);
            let height = (257_u32 >> level).max(1);
            let mut bytes = Vec::with_capacity((width * height * 4) as usize);
            for y in 0..height {
                for x in 0..width {
                    bytes.extend_from_slice(&[
                        (x % 251) as u8,
                        (y % 239) as u8,
                        level as u8 * 19,
                        255,
                    ]);
                }
            }
            ([width, height], bytes)
        })
        .collect::<Vec<_>>();
    let padded = mips
        .iter()
        .map(|(extent, _)| u64::from((extent[0] * 4).div_ceil(256) * 256) * u64::from(extent[1]))
        .sum::<u64>();
    let mut pool = FrameUploadPool::new(&device, 4 * 1024 * 1024, 8);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("4B block tail alignment reference"),
        size: 16,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let mut first = device.create_command_encoder(&Default::default());
    let mut uploads = pool.begin(&device).unwrap();
    uploads.prepare(&device, padded * 2).unwrap();
    for (level, (extent, bytes)) in mips.iter().enumerate() {
        uploads.write_texture_mip(&mut first, &texture, level as u32, bytes, *extent, 4);
    }
    // 65540B块有4B尾；第一次填满后第二次align8必须跳过，不能减法回绕。
    uploads.write(&mut first, &buffer, 0, &[1, 2, 3, 4, 5, 6, 7, 8]);
    uploads.write(&mut first, &buffer, 8, &[9, 10, 11, 12]);
    assert_eq!(uploads.bytes, padded + 12);
    assert!(uploads.copy_commands > 9, "第零层必须实际跨64KiB块");
    uploads.finish(&mut first);
    drop(uploads);
    let mut last = device.create_command_encoder(&Default::default());
    let mut uploads = pool.begin(&device).unwrap();
    uploads.replay_pending(&mut last);
    assert_eq!(uploads.replayed_bytes, padded + 12);
    uploads.finish(&mut last);
    drop(uploads);
    drop(first);
    queue.submit([last.finish()]);
    for (level, (extent, expected)) in mips.iter().enumerate() {
        let actual = io::read_mip(&texture, level as u32, *extent, &device, &queue);
        assert_eq!(&actual, expected, "mip={level}");
        super::image::save(&format!("texture-odd-mip-{level}"), "rgba", &actual);
    }
    assert_eq!(
        io::read_buffer(&buffer, &device, &queue),
        (1..=12).collect::<Vec<u8>>()
    );
    let next = pool.begin(&device).unwrap();
    assert!(!next.scene_rebuild_required);
    assert!(next.reserved() >= padded && next.reserved() <= 4 * 1024 * 1024);
}

pub(super) fn assets(
    color: [u8; 4],
    revision: u64,
    extent: [u32; 2],
) -> crate::production::RenderAssetSnapshot {
    let mut assets = super::hdr_numerics::fixture().1;
    assets.textures = vec![RenderTextureAsset {
        cooked_bc7: None,
        mip_provenance: None,
        key: "paint".into(),
        revision,
        srgb: true,
        mips: vec![RenderTextureMip {
            width: extent[0],
            height: extent[1],
            rgba8: color.repeat((extent[0] * extent[1]) as usize).into(),
        }],
    }];
    assets
}

pub(super) fn scene() -> CanvasSceneSnapshot {
    let mut scene = super::hdr_numerics::fixture().0;
    let material = &mut scene.objects[0].material;
    material.inline_surface.metallic = 0.0;
    material.inline_surface.roughness = 0.6;
    material.inline_textures.base_color = Some("paint".into());
    scene.lights[0].intensity = 8000.0;
    scene
}

pub(super) fn config() -> ProductionRendererConfig {
    let mut config = ProductionRendererConfig {
        gpu_visibility: false,
        shadow_quality: ShadowQuality::Disabled,
        ..Default::default()
    };
    config.bloom.enabled = false;
    config
}

pub(super) fn reference(
    assets: &crate::production::RenderAssetSnapshot,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Vec<u8> {
    let mut fresh = WgpuCanvasRenderer::with_config(device, FORMAT, 1, config());
    fresh.set_assets(assets);
    fresh.set_scene(&scene());
    super::image::pixels(&render_frame(&mut fresh, device, queue), device, queue)
}

#[test]
#[ignore = "真实GPU：资产修订encoder上传的部分取消/全取消恢复与独立生产图像"]
fn asset_texture_revisions_restore_after_partial_and_all_cancellation() {
    let (device, queue) = device(false);
    let first_assets = assets([180, 30, 20, 255], 1, [37, 19]);
    let mut renderer = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config());
    renderer.set_assets(&first_assets);
    renderer.set_scene(&scene());
    let prior = super::image::pixels(
        &render_frame(&mut renderer, &device, &queue),
        &device,
        &queue,
    );
    let middle_assets = assets([20, 180, 30, 255], 2, [37, 19]);
    renderer.set_assets(&middle_assets);
    let cancelled = super::local_lighting_support::encode(&mut renderer, &device, &queue).unwrap();
    let last_assets = assets([30, 20, 180, 255], 3, [37, 19]);
    renderer.set_assets(&last_assets);
    let (target, last) =
        super::local_lighting_support::encode(&mut renderer, &device, &queue).unwrap();
    drop(cancelled);
    queue.submit([last.finish()]);
    let actual = super::image::pixels(&target, &device, &queue);
    assert_eq!(actual, reference(&last_assets, &device, &queue));
    assert_ne!(actual, prior, "纹理必须真实影响生产Fragment");
    super::image::save("texture-partial-cancel", "rgba", &actual);
    let all_cancelled_assets = assets([70, 160, 35, 255], 4, [37, 19]);
    renderer.set_assets(&all_cancelled_assets);
    drop(super::local_lighting_support::encode(&mut renderer, &device, &queue).unwrap());
    let actual = super::image::pixels(
        &render_frame(&mut renderer, &device, &queue),
        &device,
        &queue,
    );
    assert_eq!(actual, reference(&all_cancelled_assets, &device, &queue));
    assert_ne!(actual, prior);
    assert!(!renderer.assets_dirty);
    super::image::save("texture-all-cancel", "rgba", &actual);
    render_frame(&mut renderer, &device, &queue);
    assert_eq!(renderer.diagnostics().resident_textures, 1);
}

#[test]
#[ignore = "真实GPU：纹理暂存预算失败不推进资产修订，完成后无隐藏Queue写入地重试"]
fn texture_pool_pressure_rejects_before_cache_commit_and_retries() {
    let (device, queue) = device(false);
    let mut config = config();
    config.upload_staging_budget_bytes = 131072;
    let old_assets = assets([180, 30, 20, 255], 1, [37, 19]);
    let new_assets = assets([30, 20, 180, 255], 2, [257, 65]);
    let mut renderer = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
    renderer.set_scene(&scene());
    renderer.set_assets(&old_assets);
    let prior = super::image::pixels(
        &render_frame(&mut renderer, &device, &queue),
        &device,
        &queue,
    );
    let (_, held) = super::local_lighting_support::encode(&mut renderer, &device, &queue).unwrap();
    renderer.set_assets(&new_assets);
    let error = match super::local_lighting_support::encode(&mut renderer, &device, &queue) {
        Err(error) => error,
        Ok(_) => panic!("旧帧占一块时新纹理暂存必须拒绝"),
    };
    assert!(matches!(
        error,
        crate::canvas_wgpu::CanvasRenderError::UploadBudgetExceeded { .. }
    ));
    assert!(renderer.assets_dirty);
    renderer.set_assets(&old_assets);
    let (target, old_again) =
        super::local_lighting_support::encode(&mut renderer, &device, &queue).unwrap();
    queue.submit([held.finish(), old_again.finish()]);
    assert_eq!(super::image::pixels(&target, &device, &queue), prior);
    renderer.set_assets(&new_assets);
    let actual = super::image::pixels(
        &render_frame(&mut renderer, &device, &queue),
        &device,
        &queue,
    );
    assert_eq!(actual, reference(&new_assets, &device, &queue));
    assert_ne!(actual, prior);
    assert!(!renderer.assets_dirty);
    super::image::save("texture-pressure-retry", "rgba", &actual);
}
