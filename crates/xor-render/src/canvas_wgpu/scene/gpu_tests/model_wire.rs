//! 真实 GPU 差分：面轮廓显式线不显示三角化对角线，原三角调试路径仍可用。
use super::*;
use crate::production::{RenderAssetSnapshot, RenderMeshVertex};

#[test]
#[ignore = "真实GPU：显式面轮廓、三角调试边和着色附件独立验收"]
fn model_wire_omits_tessellation_diagonal_in_actual_gpu_pixels() {
    let (device, queue) = device(false);
    let (scene, mut assets) = super::tangent_probe::fixture([1.; 3], false, false, 1.);
    let mesh = &mut assets.meshes[0];
    mesh.vertices = [
        [-0.75, -0.75, 0.],
        [0.75, -0.75, 0.],
        [0.75, 0.75, 0.],
        [-0.75, 0.75, 0.],
    ]
    .map(|position| RenderMeshVertex {
        position,
        normal: [0., 0., 1.],
        tangent: [1., 0., 0., 1.],
        uv: [0.; 2],
    })
    .into();
    mesh.indices = vec![0, 1, 2, 0, 2, 3].into();
    mesh.submeshes[0].index_count = 6;
    mesh.submeshes[0].edge_indices = Some(vec![0, 1, 1, 2, 2, 3, 3, 0].into());
    assets.textures.clear();
    for path in ["direct", "linear", "spatial"] {
        let mut renderer = WgpuCanvasRenderer::with_config(
            &device,
            FORMAT,
            1,
            super::interaction_frames::config(path),
        );
        renderer.set_scene(&scene);
        let mut render = |assets: &RenderAssetSnapshot, style| {
            renderer.set_assets(assets);
            renderer.set_display_style(style);
            super::interaction_frames::pixels(&mut renderer, &device, &queue)
        };
        let wire = render(&assets, CanvasDisplayStyle::Wireframe);
        let shaded = render(&assets, CanvasDisplayStyle::Shaded);
        let combined = render(&assets, CanvasDisplayStyle::ShadedEdges);
        let mut debug = assets.clone();
        debug.meshes[0].revision += 1;
        debug.meshes[0].submeshes[0].edge_indices = None;
        let triangles = render(&debug, CanvasDisplayStyle::Wireframe);
        let mut empty = assets.clone();
        empty.meshes[0].revision += 2;
        empty.meshes[0].submeshes[0].edge_indices = Some(Vec::new().into());
        let blank = render(&empty, CanvasDisplayStyle::Wireframe);
        assert_ne!(wire, blank, "模型轮廓必须实际绘出");
        assert_ne!(shaded, blank, "原三角面仍应填充");
        let mut diagonal_pixels = 0;
        for y in 26..38 {
            for x in 26..38 {
                let i = (y * 64 + x) * 4;
                assert_eq!(
                    &wire[i..i + 4],
                    &blank[i..i + 4],
                    "轮廓模式中心不应有三角对角线"
                );
                assert_eq!(
                    &combined[i..i + 4],
                    &shaded[i..i + 4],
                    "着色加边线不能叠加对角线"
                );
                if triangles[i..i + 4] != blank[i..i + 4] {
                    diagonal_pixels += 1;
                }
            }
        }
        assert!(diagonal_pixels > 0, "差分必须真正覆盖曾经错误的对角线像素");
        super::image::save(&format!("model-wire-{path}"), "rgba", &wire);
        super::image::save(&format!("triangle-debug-{path}"), "rgba", &triangles);
    }
}
