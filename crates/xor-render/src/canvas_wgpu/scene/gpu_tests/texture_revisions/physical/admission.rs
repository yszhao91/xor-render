//! 同内容双来源在单纹理硬限额真实绘制；不相同来源拒绝且不损坏上一帧。
use super::*;
use crate::canvas_wgpu::CanvasRenderError;

#[test]
#[ignore = "实际GPU：物理共享精确准入、真实像素、同修订不同内容、固定尾与失败保旧"]
fn physical_texture_sharing_admits_exact_budget_and_preserves_strict_source_failures() {
    let ctx = io::context(false);
    let (scene, assets) = input();
    let mut actual = f::renderer(
        &ctx,
        &scene,
        &assets,
        ProductionRendererConfig {
            resident_texture_budget_bytes: 352,
            ..f::config()
        },
    );
    let baseline = f::draw(&mut actual, &ctx);
    f::settle(&mut actual, &ctx);
    shared(&actual, 84, 3);
    let prior = owner(&actual, "revision-image");
    payload(&ctx, &prior.0, assets.textures[0].mips[0].rgba8.as_ref());
    f::reference(
        &actual,
        &ctx,
        &scene,
        &assets,
        &baseline,
        "physical-sharing-exact-full",
    );
    let budget = actual.scene.resident_texture_budget.clone();
    assert_eq!(budget.limit_bytes(), 352);
    assert_eq!(budget.used_bytes(), 352);
    let mut changed = assets.clone();
    changed.textures[1] = alias_texture(7, [30, 220, 70, 255]);
    assert!(actual.set_assets(&changed));
    assert!(matches!(
        f::encode(&mut actual, &ctx, true),
        Err(CanvasRenderError::GpuResourceBudgetExceeded { .. })
    ));
    assert_eq!(budget.used_bytes(), 352);
    assert_eq!(owner(&actual, ALIAS).0, prior.0);
    assert!(actual.material_texture_residency_status().pending);
    actual.set_assets(&assets);
    io::equal(
        "physical-sharing-rejected-retry",
        &f::draw(&mut actual, &ctx),
        &baseline,
    );
    // 作者路径同样逐来源严格验证；已共享的合法来源不能遮住另一个坏Some。
    let mut invalid = assets.clone();
    invalid.textures[1].srgb = true;
    invalid.textures[1].mip_provenance =
        Some(xor_asset::TextureMipProvenance::v1(xor_asset::TextureMipRecipe::LinearData).unwrap()); // 显式数据配方不能被误标为srgb来源，坏Some仍须拒绝。
    actual.set_assets(&invalid);
    assert!(f::encode(&mut actual, &ctx, true).is_err());
    assert_eq!(budget.used_bytes(), 352);
    actual.set_assets(&assets);
    io::equal(
        "physical-sharing-invalid-some-retry",
        &f::draw(&mut actual, &ctx),
        &baseline,
    );
    f::settle(&mut actual, &ctx);
    drop((prior, actual));
    super::super::super::target_budget::support::wait(ctx.device());
    assert_eq!(budget.used_bytes(), 0);

    let mut tail = f::renderer(
        &ctx,
        &scene,
        &assets,
        ProductionRendererConfig {
            resident_texture_budget_bytes: 288,
            material_texture_residency: MaterialTextureResidencyPolicy::MaxDimension(2),
            ..f::config()
        },
    );
    let capture = f::draw(&mut tail, &ctx);
    shared(&tail, 20, 2);
    let texture = owner(&tail, ALIAS);
    assert_eq!([texture.0.width(), texture.0.height()], [2, 2]);
    payload(&ctx, &texture.0, assets.textures[1].mips[1].rgba8.as_ref());
    let mut reference = f::renderer(
        &ctx,
        &scene,
        &assets,
        ProductionRendererConfig {
            material_texture_residency: MaterialTextureResidencyPolicy::MaxDimension(2),
            ..f::config()
        },
    );
    io::equal(
        "physical-sharing-exact-tail",
        &capture,
        &f::draw(&mut reference, &ctx),
    );
}
