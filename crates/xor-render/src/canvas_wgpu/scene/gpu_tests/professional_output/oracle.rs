//! 检验GPU原值与独立reader字节相等；光学上限不是格式正确性的代理。
use super::*;
fn channel(plane: usize) -> CanvasCaptureChannels {
    CanvasCaptureChannels {
        sdr: plane == 0,
        linear_hdr: plane == 1,
        depth: plane == 2,
        normal_roughness: plane == 3,
        object_id: plane == 4,
    }
}
pub(super) fn check(data: CanvasCapturedFrame, samples: SceneMsaaMode) {
    let raw: [Vec<u8>; 5] =
        std::array::from_fn(|i| data.channel_bytes(channel(i)).unwrap().to_vec());
    let ids: Vec<u32> = raw[4]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| u32::from_le_bytes(*b))
        .collect();
    assert!(ids.contains(&0));
    assert!(ids.iter().any(|id| *id > 0));
    for (index, id) in ids.iter().enumerate().filter(|(_, id)| **id > 0) {
        let d = f32::from_le_bytes(raw[2][index * 4..index * 4 + 4].try_into().unwrap());
        assert!(d > 0.0 && d <= 1.0);
        let n: [f32; 4] = std::array::from_fn(|i| {
            half::f16::from_bits(u16::from_le_bytes(
                raw[3][index * 8 + i * 2..index * 8 + i * 2 + 2]
                    .try_into()
                    .unwrap(),
            ))
            .to_f32()
        });
        assert!((n[..3].iter().map(|v| v * v).sum::<f32>() - 1.0).abs() < 0.003);
        assert!(n[3] > 0.0 && n[3] <= 1.0);
        assert!(*id <= 4);
    }
    let hdr: Vec<[f32; 4]> = raw[1]
        .as_chunks::<16>()
        .0
        .iter()
        .map(|p| {
            std::array::from_fn(|lane| {
                f32::from_le_bytes(p[lane * 4..lane * 4 + 4].try_into().unwrap())
            })
        })
        .collect();
    assert!(hdr.iter().all(|p| p.iter().all(|v| v.is_finite())));
    assert!(
        hdr.iter().any(|p| p[0] > 65504.0),
        "真实HALF存储单位反乘64后必须可超65504且不溢出"
    );
    let root = fixture::root();
    let output = root.join("capture");
    data.write_to_new_directory(&output).unwrap();
    let png = std::fs::read(output.join("image.png")).unwrap();
    let mut reader = png::Decoder::new(std::io::Cursor::new(png))
        .read_info()
        .unwrap();
    let mut decoded = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut decoded).unwrap();
    assert_eq!(&decoded[..info.buffer_size()], raw[0]);
    let exr = crate::canvas_wgpu::output_capture::decode_exr(
        &std::fs::read(output.join("image.exr")).unwrap(),
    );
    for (name, plane, lane, size, kind) in [
        ("R", 1, 0, 4, "FLOAT"),
        ("G", 1, 1, 4, "FLOAT"),
        ("B", 1, 2, 4, "FLOAT"),
        ("A", 1, 3, 4, "FLOAT"),
        ("Depth", 2, 0, 4, "FLOAT"),
        ("N.X", 3, 0, 2, "HALF"),
        ("N.Y", 3, 1, 2, "HALF"),
        ("N.Z", 3, 2, 2, "HALF"),
        ("Roughness", 3, 3, 2, "HALF"),
        ("ObjectID", 4, 0, 4, "UINT"),
    ] {
        let bpp = if plane == 1 {
            16
        } else if plane == 3 {
            8
        } else {
            4
        };
        let bits: Vec<u32> = raw[plane]
            .chunks_exact(bpp)
            .map(|p| {
                if size == 2 {
                    u32::from(u16::from_le_bytes(
                        p[lane * size..lane * size + size].try_into().unwrap(),
                    ))
                } else {
                    u32::from_le_bytes(p[lane * size..lane * size + size].try_into().unwrap())
                }
            })
            .collect();
        assert_eq!(exr[name], (kind, bits));
    }
    let metadata: serde_json::Value =
        serde_json::from_slice(&std::fs::read(output.join("frame.json")).unwrap()).unwrap();
    assert_eq!(metadata["atlas_rect"], serde_json::json!([3, 2, 37, 29]));
    assert_eq!(metadata["extent"], serde_json::json!([37, 29]));
    assert_eq!(metadata["hdr_storage_to_scene_linear_rgb"], 64);
    assert_eq!(
        metadata["source_sample_count"],
        if samples == SceneMsaaMode::Msaa4x {
            4
        } else {
            1
        }
    );
    let lookup = metadata["object_id_sources"].as_array().unwrap();
    assert_eq!(lookup[0], "");
    for id in ids.into_iter().filter(|v| *v != 0) {
        assert_ne!(lookup[id as usize], "blend-excluded");
    }
    assert!(metadata["depth_convention"]
        .as_str()
        .unwrap()
        .starts_with("ReverseZeroToOne"));
}
