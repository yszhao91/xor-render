//! 尾冲突在纯事务失败；NoRender/真正取消与旧BG配票据收费。
use super::{fixture as f, *};
#[test]
#[ignore = "实际GPU：无mip尾冲突/失败退款、NoRender、旧BG与真正取消恢复"]
fn sampler_tail_conflict_cancellation_and_old_bindings_keep_actual_owners() {
    let context = super::super::scene_msaa::fixture::context();
    let (mut scene, assets) = f::data();
    scene.objects[0]
        .material
        .inline_textures
        .samplers
        .base_color = Some(TextureSamplerDescriptor {
        min_filter: TextureMinFilter::Nearest,
        ..Default::default()
    });
    let mut actual = f::renderer(&context, &scene, &assets);
    let before = f::draw(&mut actual, &context, &scene);
    let texture_budget = actual.scene.resident_texture_budget.clone();
    let table_budget = actual.scene.instance_buffers.resource_budget().clone();
    let geometry_budget = actual.scene.geometry_pages.budget().clone();
    let target_budget = actual.scene.target_budget.clone();
    let old = actual
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_bindings_with_resources();
    let old_texture = actual
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_asset_texture_with_resource("slot0");
    let used = [
        texture_budget.used_bytes(),
        table_budget.used_bytes(),
        geometry_budget.used_bytes(),
        target_budget.used_bytes(),
    ];
    actual
        .set_material_texture_residency(MaterialTextureResidencyPolicy::MaxDimension(8))
        .unwrap();
    assert!(matches!(
        f::encode(&mut actual, &context, &scene, true),
        Err(crate::canvas_wgpu::CanvasRenderError::InvalidTextureResidency { .. })
    ));
    assert_eq!(
        actual.material_texture_residency_status().accepted,
        MaterialTextureResidencyPolicy::Full
    );
    assert_eq!(
        used,
        [
            texture_budget.used_bytes(),
            table_budget.used_bytes(),
            geometry_budget.used_bytes(),
            target_budget.used_bytes()
        ],
        "纯失败取消全部预留且原额度不变"
    );
    assert_eq!(
        old[0].0,
        actual
            .scene
            .materials
            .as_ref()
            .unwrap()
            .test_bindings_with_resources()[0]
            .0
    );
    actual
        .set_material_texture_residency(MaterialTextureResidencyPolicy::Full)
        .unwrap();
    f::equal(
        "e63-tail-rejected-retry",
        &f::draw(&mut actual, &context, &scene),
        &before,
    );
    // 只换采样作者描述；图片身份与原纹理实际分配不变。
    scene.objects[0].material.inline_textures.samplers.normal = Some(TextureSamplerDescriptor {
        wrap_s: TextureAddressMode::ClampToEdge,
        ..Default::default()
    });
    actual.set_scene(&scene);
    f::encode(&mut actual, &context, &scene, false)
        .unwrap()
        .submit(&context);
    let cache = actual.scene.materials.as_ref().unwrap();
    let next = cache.test_asset_texture_with_resource("slot0");
    assert_eq!(old_texture.0, next.0);
    assert!(old_texture.1.same_allocation(&next.1));
    assert_ne!(old[0].0, cache.test_bindings_with_resources()[0].0);
    let after = f::draw(&mut actual, &context, &scene);
    // 全取消的真实encoder丢弃，下一实际Render按同权威作者状态恢复。
    scene.objects[0].material.inline_textures.samplers.occlusion = Some(TextureSamplerDescriptor {
        wrap_t: TextureAddressMode::MirrorRepeat,
        ..Default::default()
    });
    actual.set_scene(&scene);
    let cancelled = f::encode(&mut actual, &context, &scene, true).unwrap();
    drop(cancelled);
    let restored = f::draw(&mut actual, &context, &scene);
    let mut fresh = f::renderer(&context, &scene, &assets);
    let reference = f::draw(&mut fresh, &context, &scene);
    f::equal("e63-sampler-cancel-recovery", &restored, &reference);
    assert_ne!(after.hdr, restored.hdr, "AO采样寻址必须真实影响图像");
    // 原观察BG带同次parameter/48B/texture票据；renderer消失不能提前退款。
    drop(fresh);
    drop(actual);
    drop(next);
    drop(old_texture);
    assert!(texture_budget.used_bytes() > 0);
    assert!(table_budget.used_bytes() > 0);
    drop(old);
    for budget in [texture_budget, table_budget, geometry_budget, target_budget] {
        assert_eq!(budget.used_bytes(), 0, "最后真实owner释放退款");
    }
}
