//! 在同一三角形内部比较硬遮罩。几何边界无法在这个测区产生分数覆盖。
use super::{fixture::*, *};
use crate::production::RenderAlphaMode;

#[test]
#[ignore = "真实 GPU：逐样本 UV 在遮罩内部保留四个独立深度样本"]
fn sampled_pbr_preserves_partial_cutouts_inside_a_single_triangle() {
    let context = context();
    let (mut scene, mut assets) = triangle();
    let mesh = &mut assets.meshes[0];
    mesh.revision += 1;
    for vertex in Arc::make_mut(&mut mesh.vertices) {
        vertex.uv = [4.0 * vertex.position[0] + 1.6 * vertex.position[1], 0.5];
    }
    let texture = super::super::alpha_reference::fixture(false).1.textures[0].clone();
    scene.objects[0].material.inline_textures.base_color = Some(texture.key.clone());
    scene.objects[0].material.inline_surface.alpha_mode = RenderAlphaMode::Mask;
    scene.objects[0].material.inline_surface.alpha_cutoff = 0.5;
    assets.textures = vec![texture];
    let request = request(
        "叶卡",
        PhysicalCanvasRect::new(0, 0, 64, 64),
        RenderCanvasProfile::Cad,
    );
    let fractions = |mode| {
        let mut renderer = renderer(&context, config(mode, u64::MAX), 1);
        renderer.set_assets(&assets);
        renderer.set_scene(&scene);
        let frame = capture(&mut renderer, &context, std::slice::from_ref(&request));
        let mut histogram = [0usize; 5];
        for y in 32..43 {
            for x in 26..38 {
                let red = super::super::hdr_probe::pixel(&frame.hdr, y * 64 + x)[0];
                let samples = red * 64.0 * 4.0;
                assert!((samples - samples.round()).abs() < 0.001);
                histogram[samples.round() as usize] += 1;
            }
        }
        histogram
    };
    let old = fractions(SceneMsaaMode::Msaa4x);
    let sampled = fractions(SceneMsaaMode::Msaa4xSampledPbr);
    let full = fractions(SceneMsaaMode::Msaa4xSampleShading);
    assert!(old[0] > 0 && old[4] > 0);
    assert_eq!(old[1..4], [0; 3]);
    assert!(sampled[0] > 0 && sampled[4] > 0 && sampled[1..4].iter().sum::<usize>() > 8);
    assert_eq!(full, sampled, "完整光照插值不能丢失既有UV遮罩样本覆盖");
}
