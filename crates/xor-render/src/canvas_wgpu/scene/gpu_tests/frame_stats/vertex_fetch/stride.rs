//! 固定顶点布局、提交和覆盖检查。
use super::*;

#[test]
#[ignore = "真实 GPU 受控网格，输入为校验过的平板二进制数据"]
fn same_pixels_same_indices() {
    let dir = std::env::var_os("XOR_RENDER_GRID_DIR").expect("需要指定已校验的网格目录");
    let dir = std::path::PathBuf::from(dir);
    let (d, q) = device(true);
    let mut result = Vec::new();
    let cases: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("cases.json")).unwrap()).unwrap();
    for name in ["full", "medium", "dense"] {
        let bytes = std::fs::read(dir.join("Assets").join(format!("{name}.glb"))).unwrap();
        let offset = cases[name]["offset"].as_u64().unwrap() as usize;
        let (w, h) = match name {
            "full" => (1, 1),
            "medium" => (512, 288),
            _ => (1024, 576),
        };
        let n = (w + 1) * (h + 1);
        let (attributes, indices) = bytes[offset..].split_at(n * 32);
        assert_eq!(indices.len(), w * h * 24);
        let run = Run {
            d: &d,
            q: &q,
            count: (indices.len() / 4) as u32,
            indices: d.create_buffer_init(&util::BufferInitDescriptor {
                label: None,
                contents: indices,
                usage: BufferUsages::INDEX,
            }),
            color: target(&d, TextureFormat::Rgba16Float),
            depth: target(&d, TextureFormat::Depth32Float),
        };
        let mut reference = None;
        let mut modes = vec![
            (72, 1, false, false),
            (40, 1, false, false),
            (40, 1, true, false),
            (40, 1, false, true),
        ];
        if w > 1 {
            modes.extend([(40, 64, false, false), (40, 64, true, false)]);
        }
        for reverse in [false, true] {
            if reverse {
                modes.reverse();
            }
            for &(stride, draws, indirect, discard) in &modes {
                let mut data = vec![0u8; stride * n];
                for (i, row) in data.chunks_exact_mut(stride).enumerate() {
                    row[..12].copy_from_slice(&attributes[i * 12..][..12]);
                    row[12..24].copy_from_slice(&attributes[(n + i) * 12..][..12]);
                    let offset = if stride == 72 { 40 } else { 24 };
                    row[offset..offset + 16]
                        .copy_from_slice(bytemuck::bytes_of(&[0.15f32, 0.55, 0.8, 1.0]));
                }
                let vertex = d.create_buffer_init(&util::BufferInitDescriptor {
                    label: None,
                    contents: &data,
                    usage: BufferUsages::VERTEX,
                });
                let (samples, pixels) = run.measure(
                    &vertex,
                    &pipeline(&d, stride as u64, discard),
                    draws,
                    indirect,
                );
                if let Some(expected) = &reference {
                    assert!(&pixels == expected, "附件不一致");
                } else {
                    assert_eq!(
                        pixels.chunks_exact(2).filter(|px| px[1] != 0).count(),
                        1679616
                    );
                    reference = Some(pixels);
                }
                result.push(
                    serde_json::json!({"mesh":name,"stride":stride,"draws":draws,
                    "indirect":indirect,"discard":discard,"reverse":reverse,"gpu":samples}),
                );
            }
        }
    }
    save(
        "vertex-fetch",
        "json",
        &serde_json::to_vec(&result).unwrap(),
    );
}
