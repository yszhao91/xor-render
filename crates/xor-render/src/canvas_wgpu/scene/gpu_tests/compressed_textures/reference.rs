//! 只从官方native块独立bcdec解码，不借实际cache/计划；RGBA参考走正常生产上传。
use super::{fixture as f, *};
pub(super) fn decoded(assets: &RenderAssetSnapshot) -> RenderAssetSnapshot {
    let mut snapshot = assets.clone();
    let mut facts = Vec::new();
    for texture in &mut snapshot.textures {
        let chain = texture.cooked_bc7.as_ref().unwrap();
        let mut decoded = Vec::new();
        for (level, mip) in chain.mips.iter().enumerate() {
            let rgba = decode(mip);
            let source = &texture.mips[level].rgba8;
            let different = rgba
                .iter()
                .zip(source.iter())
                .filter(|(a, b)| a != b)
                .count();
            let max_error = rgba
                .iter()
                .zip(source.iter())
                .map(|(a, b)| a.abs_diff(*b))
                .max()
                .unwrap();
            super::super::image::save(
                &format!("e54-decoded-{}-mip{level}", texture.key),
                "rgba",
                &rgba,
            );
            facts.push(serde_json::json!({"key":texture.key,"mip":level,"channel_differences":different,
                "max_author_u8_error":max_error,"claim":"独立解块相对原作者有损失真观察；不是GPU正确性或质量阈值"}));
            decoded.push(RenderTextureMip {
                width: mip.width,
                height: mip.height,
                rgba8: rgba.into(),
            });
        }
        texture.mips = decoded;
        texture.cooked_bc7 = None;
    }
    f::json(
        "e54-independent-decoder-author-distortion",
        serde_json::json!({"decoder":"bcdec_rs=0.2.0 safe Rust","observations":facts}),
    );
    snapshot
}
/// 每块独立64B scratch；末层只裁合法作者texel，不把padding像素接到下一行。
fn decode(mip: &xor_asset::Bc7Mip) -> Vec<u8> {
    let mut rgba = vec![0; (mip.width * mip.height * 4) as usize];
    let blocks_wide = mip.width.div_ceil(4);
    for (index, block) in mip.blocks.as_chunks::<16>().0.iter().enumerate() {
        let mut pixels = [0; 64];
        bcdec_rs::bc7(block, &mut pixels, 16);
        let bx = index as u32 % blocks_wide * 4;
        let by = index as u32 / blocks_wide * 4;
        for y in 0..4 {
            for x in 0..4 {
                if bx + x < mip.width && by + y < mip.height {
                    let to = (((by + y) * mip.width + bx + x) * 4) as usize;
                    let from = ((y * 4 + x) * 4) as usize;
                    rgba[to..to + 4].copy_from_slice(&pixels[from..from + 4]);
                }
            }
        }
    }
    rgba
}
pub(super) fn image(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    mut config: ProductionRendererConfig,
) -> (WgpuCanvasRenderer, f::Capture) {
    config.material_texture_encoding = MaterialTextureEncodingPolicy::Rgba8;
    let mut renderer = f::renderer(context, scene, assets, config);
    let capture = f::draw(&mut renderer, context);
    (renderer, capture)
}
