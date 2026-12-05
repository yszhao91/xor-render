//! 同一相机的双视口具有独立灯目录，像素索引需相对视口原点。
use super::local_lighting_support::{config, encode_requests, fixture};
use super::*;

fn request(id: &str, rect: PhysicalCanvasRect) -> RenderCanvasRequest {
    RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        view_camera: None,
        id: id.into(),
        rect,
        profile: RenderCanvasProfile::Scene3D,
        clear_color: [0.0, 0.0, 0.0, 1.0],
    }
}

#[test]
#[ignore = "真实GPU：左右双视口多灯图像、独立目录及空/裁剪请求的slot归属"]
fn forward_plus_multiple_views_keep_viewport_origin_and_filtered_slots() {
    let (device, queue) = device(false);
    let config = config();
    let (scene, assets) = fixture(6);
    let mut renderer = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
    renderer.set_assets(&assets);
    renderer.set_scene(&scene);
    let views = [
        request("left", PhysicalCanvasRect::new(0, 0, 32, 64)),
        request("right", PhysicalCanvasRect::new(32, 0, 32, 64)),
    ];
    let (texture, encoder) = encode_requests(&mut renderer, &device, &queue, &views).unwrap();
    assert_eq!(renderer.diagnostics().local_lighting.compute_dispatches, 2);
    queue.submit([encoder.finish()]);
    let pixels = super::image::pixels(&texture, &device, &queue);
    for y in 0..64 {
        for x in 0..32 {
            let left = (y * 64 + x) * 4;
            let right = (y * 64 + x + 32) * 4;
            assert_eq!(
                &pixels[left..left + 4],
                &pixels[right..right + 4],
                "同尺寸相机左右HDR光照不同：x={x} y={y}"
            );
        }
    }
    super::image::save("local-two-views", "rgba", &pixels);
    let padded = [
        request("empty-first", PhysicalCanvasRect::new(0, 0, 0, 64)),
        request("outside", PhysicalCanvasRect::new(128, 0, 64, 64)),
        views[0].clone(),
        views[1].clone(),
    ];
    let (texture, encoder) = encode_requests(&mut renderer, &device, &queue, &padded).unwrap();
    assert_eq!(
        renderer.diagnostics().local_lighting.compute_dispatches,
        2,
        "空/目标外请求不创建伪灯目录"
    );
    queue.submit([encoder.finish()]);
    let filtered = super::image::pixels(&texture, &device, &queue);
    assert_eq!(
        pixels, filtered,
        "过滤前序请求不能把灯矩阵/目录错配到原slot"
    );
    super::image::save("local-two-views-filtered", "rgba", &filtered);
}
