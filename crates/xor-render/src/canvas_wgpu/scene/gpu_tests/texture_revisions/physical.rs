//! 固定质量共享沿原生产renderer、真实Shader和同预算域验收，不增加测试渲染器。
use super::{fixture as f, *};
use crate::canvas_wgpu::resource_budget::ResourceLease;
mod admission;
mod lifecycle;
mod policy;
type Owner = (wgpu::Texture, ResourceLease);
const ALIAS: &str = "alias-image";

fn input() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, mut assets) = data::input();
    for object in &mut scene.objects[12..] {
        object.material.inline_textures.emissive = Some(ALIAS.into());
    }
    let mut alias = data::texture(7, [210, 30, 40, 255]);
    alias.key = ALIAS.into();
    assert!(!Arc::ptr_eq(
        &assets.textures[0].mips[0].rgba8,
        &alias.mips[0].rgba8
    ));
    assets.textures.push(alias);
    (scene, assets)
}
fn owner(renderer: &WgpuCanvasRenderer, key: &str) -> Owner {
    renderer
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_asset_texture_with_resource(key)
}
fn shared(renderer: &WgpuCanvasRenderer, bytes: u64, levels: u32) {
    let a = owner(renderer, "revision-image");
    let b = owner(renderer, ALIAS);
    assert_eq!(a.0, b.0);
    assert!(a.1.same_allocation(&b.1));
    let cache = renderer.scene.materials.as_ref().unwrap();
    let stats = cache.resident_stats();
    assert_eq!(stats.current_capacity_bytes, 268 + bytes);
    assert_eq!(stats.resource_count, 5);
    assert_eq!(stats.mip_levels, 4 + levels);
    assert_eq!(
        cache.resident_texture_count(),
        2,
        "逻辑目录不因物理共享少报资产"
    );
}
fn payload(ctx: &Arc<GpuContext>, texture: &wgpu::Texture, expected: &[u8]) {
    assert_eq!(
        super::super::target_budget::support::read(texture, 4, ctx.device(), ctx.queue()),
        expected
    );
}
fn alias_texture(revision: u64, color: [u8; 4]) -> RenderTextureAsset {
    let mut texture = data::texture(revision, color);
    texture.key = ALIAS.into();
    texture
}
