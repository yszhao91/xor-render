//! 观察公开Canvas已编码的真实producer；复用冻结Reverse-Z min oracle，不另手工计划或提交M1。
use super::*;

pub(in crate::canvas_wgpu::scene::gpu_tests) fn observe(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &WgpuCanvasRenderer,
    label: &str,
) -> Vec<String> {
    let views = renderer.scene.occlusion.test_views();
    let mut errors = Vec::new();
    if views.len() != 1 {
        errors.push(format!("{label}实际producer view数={}", views.len()));
    }
    for view in views {
        // 配对Lease随实际Texture观察存活，全部回读完毕后同域Drop，不制造免费host。
        let depth = readback::texture(device, queue, &view.depth.0, 0, view.extent);
        let levels = view
            .mips
            .iter()
            .enumerate()
            .map(|(level, &extent)| {
                readback::texture(device, queue, &view.hzb.0, level as u32, extent)
            })
            .collect();
        let pixels = capture::ViewPixels {
            slot: view.slot,
            extent: view.extent,
            mips: view.mips,
            depth,
            levels,
        };
        let expected = oracle::pyramid(&pixels);
        bits(&format!("{label}-slot{}-depth", pixels.slot), &pixels.depth);
        for (mip, (actual, expected)) in pixels.levels.iter().zip(&expected).enumerate() {
            bits(
                &format!("{label}-slot{}-mip{mip}-actual", pixels.slot),
                actual,
            );
            bits(
                &format!("{label}-slot{}-mip{mip}-expected", pixels.slot),
                expected,
            );
            if let Some(first) = actual.iter().zip(expected).position(|(a, b)| a != b) {
                errors.push(format!(
                    "{label} slot{} mip{mip}全像素min不同首texel={first}",
                    pixels.slot
                ));
            }
            if actual.len() != expected.len() {
                errors.push(format!("{label} mip{mip}长度不符"));
            }
        }
        if pixels.extent != [64, 64] || pixels.slot != 0 {
            errors.push(format!("{label}生产slot/实际extent错误"));
        }
        if pixels
            .depth
            .iter()
            .any(|&b| !f32::from_bits(b).is_finite() || !(0.0..=1.0).contains(&f32::from_bits(b)))
        {
            errors.push(format!("{label}实际seed depth非有限/越界"));
        }
        if pixels
            .depth
            .iter()
            .filter(|&&b| f32::from_bits(b) > 0.0)
            .count()
            <= 16
        {
            errors.push(format!("{label}没有真实非空seed光栅覆盖"));
        }
    }
    if let Some(raw) = renderer.scene.occlusion.test_catalog_buffers() {
        let words: [Vec<u32>; 6] =
            std::array::from_fn(|i| capture::buffer(device, queue, &raw[i].0));
        for (i, values) in words.iter().enumerate() {
            bits(&format!("{label}-catalog{i}"), values);
        }
        let bins = words[1].as_chunks::<8>().0;
        let args = words[3].as_chunks::<5>().0;
        if bins.len() != args.len() {
            errors.push(format!("{label}实际bin/args条数不符"));
        }
        for (index, (bin, arg)) in bins.iter().zip(args).enumerate() {
            if *arg != [bin[3], bin[1], bin[2], 0, 0] {
                errors.push(format!(
                    "{label} bin{index}实际GPU opaque args与真实目录不符"
                ));
            }
        }
    } else {
        errors.push(format!("{label}未实际创建生产catalog"));
    }
    errors
}

fn bits(label: &str, values: &[u32]) {
    super::super::image::save(
        label,
        "u32le",
        &values
            .iter()
            .flat_map(|b| b.to_le_bytes())
            .collect::<Vec<_>>(),
    );
}
