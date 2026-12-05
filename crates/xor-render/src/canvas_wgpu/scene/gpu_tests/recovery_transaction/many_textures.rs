//! 四十张实际材质纹理触发索引；纯读与可重放 Copy 的最后拥有者分别退款。

use super::super::resident_texture::{raw, support as resident};
use super::super::{device, target_budget::support as frame, texture_uploads};
use super::support;
use crate::{
    canvas_scene::CanvasSceneSnapshot,
    canvas_wgpu::WgpuCanvasRenderer,
    production::{RenderAssetSnapshot, RenderTextureAsset, RenderTextureMip},
};

const COUNT: usize = 40;
const EXTENT: [u32; 2] = [160, 100];
const BANK_BYTES: u64 = 268;
const VERSION_BYTES: u64 = 40 * 4 * 4 * 4;
const QUOTA: u64 = BANK_BYTES + VERSION_BYTES * 2;

fn fixture(revision: u64) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let mut scene = texture_uploads::scene();
    let prototype = scene.objects[0].clone();
    scene.objects = (0..COUNT)
        .map(|index| {
            let mut object = prototype.clone();
            object.id = format!("many-texture-{index}");
            object.position = [
                ((index % 8) as f32 - 3.5) * 0.36,
                ((index / 8) as f32 - 2.0) * 0.36,
                0.0,
            ];
            object.scale = [0.18; 3];
            object.material.inline_textures.base_color = Some(format!("many-paint-{index}"));
            object.material.inline_surface.metallic = 0.15;
            object.material.inline_surface.emissive_strength = 0.05;
            // 所有对象实际绑定 FlatNormal/WhiteLinear/WhiteSrgb；第零个另消费 Missing。
            if index == 0 {
                object.material.inline_textures.occlusion = Some("missing-many-occlusion".into());
            }
            object
        })
        .collect();
    let mut assets = texture_uploads::assets([0; 4], revision, [4, 4]);
    assets.textures = (0..COUNT)
        .map(|index| {
            let tint = 140 + index as u8 * 2;
            let color = if revision == 1 {
                [tint, 30 + index as u8, 20, 255]
            } else {
                [20, 30 + index as u8, tint, 255]
            };
            RenderTextureAsset {
                cooked_bc7: None,
                mip_provenance: None,
                key: format!("many-paint-{index}"),
                revision,
                srgb: true,
                // 明确只有mip0：每版2560B，不按full-mip费用或padding暂存算常驻。
                mips: vec![RenderTextureMip {
                    width: 4,
                    height: 4,
                    rgba8: color.repeat(16).into(),
                }],
            }
        })
        .collect();
    (scene, assets)
}

fn assert_real_assets(
    renderer: &WgpuCanvasRenderer,
    assets: &RenderAssetSnapshot,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
) {
    let owners: Vec<_> = assets
        .textures
        .iter()
        .map(|asset| resident::owner(renderer, &asset.key))
        .collect();
    for (index, (owner, asset)) in owners.iter().zip(&assets.textures).enumerate() {
        assert!(!owners[..index].iter().any(|old| old.0 == owner.0));
        assert!(!owners[..index]
            .iter()
            .any(|old| old.1.same_allocation(&owner.1)));
        raw::assert_asset(
            owner,
            asset,
            device,
            queue,
            &format!("{label}-texture{index}"),
        );
    }
    // rawTexture观察与lease同作用域释放，不能成为换代后未计费的隐藏拥有者。
    drop(owners);
}

fn assert_all_cells_changed(prior: &frame::Capture, updated: &frame::Capture) {
    assert_eq!(updated.hdr.len(), (EXTENT[0] * EXTENT[1] * 8) as usize);
    for index in 0..COUNT {
        let world_x = ((index % 8) as f32 - 3.5) * 0.36;
        let world_y = ((index / 8) as f32 - 2.0) * 0.36;
        // fixture真正正交相机vertical=2、aspect=1.6；每个中心都在各自三角形内部。
        let x = ((world_x / 3.2 + 0.5) * EXTENT[0] as f32).floor() as usize;
        let y = ((0.5 - world_y / 2.0) * EXTENT[1] as f32).floor() as usize;
        let offset = (y * EXTENT[0] as usize + x) * 8;
        assert!(
            updated.hdr[offset..offset + 6].iter().any(|&v| v != 0),
            "第{index}个实际网格必须绘制"
        );
        assert_ne!(
            &prior.hdr[offset..offset + 6],
            &updated.hdr[offset..offset + 6],
            "第{index}张资产必须真实影响生产FS"
        );
    }
}

#[test]
#[ignore = "真实GPU：40唯一纹理走帧索引，NoRender复制目标与旧纯读最后拥有者分离退款"]
fn many_unique_texture_reads_retire_without_no_render_inheritance() {
    let (device, queue) = device(false);
    let (scene, a) = fixture(1);
    let (_, b) = fixture(2);
    let mut config = support::config(262144);
    config.resident_texture_budget_bytes = QUOTA;
    let mut renderer = support::configured(&device, &scene, &a, config);
    let budget = renderer.scene.resident_texture_budget.clone();
    assert_eq!(budget.limit_bytes(), 5388);
    let prior = support::draw(&mut renderer, &device, &queue, EXTENT);
    assert_eq!(renderer.diagnostics().visible_objects, COUNT as u32);
    support::compare(
        "recovery-many40-prior",
        &prior,
        &support::fresh(&device, &queue, &scene, &a, config, EXTENT),
    );
    assert_real_assets(&renderer, &a, &device, &queue, "recovery-many40-prior-raw");
    support::settle(&mut renderer, &device);
    resident::assert_current(&renderer, VERSION_BYTES, 44, 44);
    assert_eq!(budget.used_bytes(), BANK_BYTES + VERSION_BYTES);
    let bank = resident::bank(&renderer);
    assert_eq!(
        bank.iter().map(|owner| owner.1.bytes()).sum::<u64>(),
        BANK_BYTES
    );
    let missing = resident::owner(&renderer, "missing-many-occlusion");
    assert_eq!(missing.0, bank[3].0);
    assert!(missing.1.same_allocation(&bank[3].1));
    drop(missing);

    let old_reader = frame::encode(&mut renderer, &device, &queue, EXTENT).unwrap();
    assert_eq!(resident::texture_upload_bytes(&renderer), 0);
    assert_eq!(
        renderer.upload_pool.test_pending_transfer_count(),
        2,
        "stable A仅有Scene/Post uniform Copy"
    );
    assert!(
        renderer.upload_pool.test_last_read_resource_count() >= COUNT + 4,
        "40真实资产与4实际fallback读票据必须超过32小路径"
    );

    renderer.set_assets(&b);
    let copy_only =
        frame::encode_requests(&mut renderer, &device, &queue, EXTENT, EXTENT, &[]).unwrap();
    assert!(copy_only.hdr.is_none());
    assert_eq!(
        renderer.upload_pool.test_last_read_resource_count(),
        0,
        "NoRender重放旧uniform及更新B，但不得挂旧材质actual-read"
    );
    let held_copy = copy_only.encoder.finish();
    assert_eq!(budget.used_bytes(), QUOTA);

    let updated = support::draw(&mut renderer, &device, &queue, EXTENT);
    assert_eq!(renderer.diagnostics().visible_objects, COUNT as u32);
    support::compare(
        "recovery-many40-updated",
        &updated,
        &support::fresh(&device, &queue, &scene, &b, config, EXTENT),
    );
    assert_all_cells_changed(&prior, &updated);
    assert_real_assets(
        &renderer,
        &b,
        &device,
        &queue,
        "recovery-many40-updated-raw",
    );
    support::settle(&mut renderer, &device);
    assert_eq!(renderer.upload_pool.test_pending_transfer_count(), 0);
    assert_eq!(
        budget.used_bytes(),
        QUOTA,
        "B已完成，host持旧A纯读仍应收费2560B"
    );
    resident::assert_current(&renderer, VERSION_BYTES, 44, 44);
    for (current, old) in resident::bank(&renderer).iter().zip(&bank) {
        assert_eq!(current.0, old.0);
        assert!(current.1.same_allocation(&old.1));
    }

    // 完成之后再编码无采样宿主帧，不能让空索引容量或恢复日志续持旧A。
    let after_complete =
        frame::encode_requests(&mut renderer, &device, &queue, EXTENT, EXTENT, &[]).unwrap();
    assert_eq!(renderer.upload_pool.test_last_read_resource_count(), 0);
    let held_empty = after_complete.encoder.finish();
    drop(old_reader);
    support::settle(&mut renderer, &device);
    assert_eq!(
        budget.used_bytes(),
        BANK_BYTES + VERSION_BYTES,
        "两个NoRender宿主仍持有，旧40个pure-read必须一次性退费2560B"
    );
    drop(bank);
    drop(renderer);
    assert_eq!(
        budget.used_bytes(),
        VERSION_BYTES,
        "只有实际B TextureCopy目标仍收费，未读bank不能随重放继承"
    );
    drop(held_empty);
    assert_eq!(budget.used_bytes(), VERSION_BYTES);
    drop(held_copy);
    assert_eq!(budget.used_bytes(), 0, "最后Copy命令拥有者释放才退款");
}
