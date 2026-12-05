//! 二进制可表示采样相位：64²作者场在32²视口的子采样坐标为texel的1/4与3/4。
use super::*;
use std::{
    io::Write,
    sync::atomic::{AtomicU64, Ordering},
};
use xor_asset::{
    TextureImportSettings, TextureImporter, TextureMipRecipe, TextureNormalStatistics,
    TextureNormalY, TexturePayload,
};
static NEXT: AtomicU64 = AtomicU64::new(1);

pub(super) fn cook() -> TexturePayload {
    let mut rgba = Vec::with_capacity(64 * 64 * 4);
    for y in 0..64 {
        for x in 0..64 {
            rgba.extend([
                if x % 2 == 0 { 112 } else { 143 },
                if y % 2 == 0 { 112 } else { 143 },
                251,
                255,
            ]);
        }
    }
    let mut png = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png, 64, 64);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&rgba)
            .unwrap();
    }
    let path = std::env::temp_dir().join(format!(
        "xor-e73-{}-{}.png",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&path)
        .unwrap();
    file.write_all(&png).unwrap();
    drop(file);
    let payload = TextureImporter::new().load_payload(
        &path,
        &TextureImportSettings {
            srgb: false,
            mip_recipe: TextureMipRecipe::TangentNormal {
                source_y: TextureNormalY::Positive,
            },
            normal_statistics: TextureNormalStatistics::MomentsV1,
            ..Default::default()
        },
    );
    std::fs::remove_file(path).unwrap();
    let payload = payload.unwrap();
    super::super::image::save("e73-author", "png", &png);
    super::super::image::save("e73-author", "cook", &payload.encode().unwrap());
    assert_eq!(payload.mips[0].rgba8.as_ref(), rgba);
    for mip in &payload.mips[1..] {
        assert!(mip
            .rgba8
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| *p == [128, 128, 255, 255]));
    }
    payload
}

pub(super) fn scene(
    payload: &TexturePayload,
    nonorthogonal: bool,
    scale: f32,
) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, mut assets) = fixture::data(payload);
    // 新mode不要求侧载；无真实配对目录，不能把旧plane声明当作实际消费。
    assets.normal_statistics.clear();
    scene.camera.as_mut().unwrap().projection = CanvasProjection::Orthographic {
        vertical_size: 2.,
        near: 0.1,
        far: 10.,
    };
    scene.objects[0].material.inline_surface.normal_scale = scale;
    if nonorthogonal {
        let mesh = &mut assets.meshes[0];
        let mut vertices = mesh.vertices.to_vec();
        for vertex in &mut vertices {
            // 两端均是合法单位作者T；w差异令片元插值T/B非正交，不偷偷单位化列。
            let left = vertex.position[0] < 0.;
            vertex.tangent = [
                0.8,
                if left { 0.6 } else { -0.6 },
                0.,
                if left { 1. } else { -1. },
            ];
        }
        mesh.vertices = vertices.into();
    }
    (scene, assets)
}

pub(super) fn request(profile: RenderCanvasProfile) -> RenderCanvasRequest {
    let mut request = fixture::request(EXTENT, profile);
    request.view_camera.as_mut().unwrap().camera.projection = CanvasProjection::Orthographic {
        vertical_size: 2.,
        near: 0.1,
        far: 10.,
    };
    request
}
