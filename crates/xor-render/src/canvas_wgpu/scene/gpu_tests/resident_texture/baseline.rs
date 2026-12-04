//! 首次固定268B准入与四张实际默认纹理；包括Queue初始化的真实payload。
use super::{support::*, *};

#[test]
#[ignore = "真实GPU：267B拒绝在fallback创建前，额度不sanitize且不挂上传日志"]
fn baseline_one_byte_short_rejects_before_material_bank_creation() {
    let (device, queue) = device(false);
    let (scene, assets) = fixtures::defaults();
    let mut renderer = make(&device, &scene, &assets, 267);
    assert_eq!(renderer.scene.resident_texture_budget.limit_bytes(), 267);
    assert_budget_error(rejection(&mut renderer, &device, &queue), 268, 0, 267);
    assert!(renderer.scene.materials.is_none());
    assert!(renderer.assets_dirty);
    assert_eq!(renderer.scene.resident_texture_budget.used_bytes(), 0);
    assert_eq!(renderer.upload_pool.test_pending_transfer_count(), 0);
    assert!(!renderer.diagnostics().resident_texture_memory.recorded);
    assert_eq!(renderer.diagnostics().frame_index, 0);
}

#[test]
#[ignore = "真实GPU：268B创建真四fallback，逐字节读取格式与payload并匹配同配置fresh HDR"]
fn baseline_exactly_admits_four_real_initialized_fallbacks() {
    let (device, queue) = device(false);
    let (scene, assets) = fixtures::defaults();
    let mut renderer = make(&device, &scene, &assets, BASELINE);
    let actual = draw(&mut renderer, &device, &queue);
    compare(
        "resident-baseline-268",
        &actual,
        &scene,
        &assets,
        &device,
        &queue,
    );
    settle(&mut renderer, &device);
    assert_current(&renderer, 0, 4, 4);
    assert_eq!(renderer.scene.resident_texture_budget.used_bytes(), 268);
    assert_eq!(renderer.diagnostics().resident_textures, 0);
    let memory = renderer.diagnostics().resident_texture_memory;
    assert!(memory.recorded);
    assert_eq!(
        (
            memory.current_capacity_bytes,
            memory.live_capacity_bytes,
            memory.retained_capacity_bytes,
            memory.budget_bytes
        ),
        (268, 268, 0, 268)
    );
    let bank = bank(&renderer);
    for (index, (texture, lease)) in bank.iter().enumerate() {
        assert!(!bank[..index].iter().any(|(prior, _)| prior == texture));
        assert_eq!(texture.mip_level_count(), 1);
        let expected = match index {
            0 | 1 => vec![255; 4],
            2 => vec![128, 128, 255, 255],
            _ => fixtures::checker(),
        };
        assert_eq!(lease.bytes(), expected.len() as u64);
        assert_eq!(
            (texture.width(), texture.height()),
            if index == 3 { (8, 8) } else { (1, 1) }
        );
        assert_eq!(
            texture.format(),
            if index == 0 || index == 3 {
                wgpu::TextureFormat::Rgba8UnormSrgb
            } else {
                wgpu::TextureFormat::Rgba8Unorm
            }
        );
        assert_eq!(raw::mip(&bank[index], 0, &device, &queue), expected);
    }
    drop(bank);
    assert_eq!(
        texture_upload_bytes(&renderer),
        0,
        "首268B保留固定Queue初始化，不伪记encoder asset上传"
    );
    let budget = renderer.scene.resident_texture_budget.clone();
    drop(renderer);
    assert_eq!(budget.used_bytes(), 0);
}
