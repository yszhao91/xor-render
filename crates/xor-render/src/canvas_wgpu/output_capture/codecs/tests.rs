//! 独立PNG/OpenEXR读取器验证原字节/整数类型，不用本writer反向模拟。
use super::*;
use crate::canvas::PhysicalCanvasRect;
use crate::canvas_wgpu::output_capture::{
    layout::CaptureLayout, CanvasCaptureChannels, CanvasCaptureRequest,
};
use std::io::Cursor;
#[test]
fn professional_output_codecs_preserve_hdr_aov_types_and_selective_cost() {
    let request = CanvasCaptureRequest {
        view_id: "actual".into(),
        rect: PhysicalCanvasRect::new(0, 0, 3, 2),
        target_extent: [3, 2],
        channels: CanvasCaptureChannels::ALL,
    };
    let layout = CaptureLayout::new(&wgpu::Limits::default(), &request).unwrap();
    assert_eq!(layout.cpu_bytes, 36 * 3 * 2);
    assert_eq!(layout.work_bytes, 4096 + 32 * 3);
    assert_eq!(layout.planes[1].unwrap().bpp, 8);
    assert_eq!(layout.planes[1].unwrap().cpu_bpp, 16);
    let mut pixels = vec![0; layout.cpu_bytes];
    let sdr = [17u8, 83, 129, 255].repeat(6);
    pixels[..24].copy_from_slice(&sdr);
    let halfs = [
        half::f16::from_f32(65504.0).to_bits(),
        half::f16::from_f32(2.0).to_bits(),
        half::f16::from_f32(-0.125).to_bits(),
        0x3c00,
    ];
    let normals = [0xbc00u16, 0, 0, 0x3800];
    for p in 0..6 {
        let source: Vec<u8> = halfs.iter().flat_map(|v| v.to_le_bytes()).collect();
        let o = layout.planes[1].unwrap().cpu_offset + p * 16;
        crate::canvas_wgpu::output_capture::readback::decode_hdr_row(
            &source,
            &mut pixels[o..o + 16],
        );
        let o = layout.planes[2].unwrap().cpu_offset + p * 4;
        pixels[o..o + 4].copy_from_slice(&0.75f32.to_le_bytes());
        for (i, v) in normals.iter().enumerate() {
            let o = layout.planes[3].unwrap().cpu_offset + p * 8 + i * 2;
            pixels[o..o + 2].copy_from_slice(&v.to_le_bytes());
        }
        let o = layout.planes[4].unwrap().cpu_offset + p * 4;
        pixels[o..o + 4].copy_from_slice(&0x12345678u32.to_le_bytes());
    }
    let mut encoded = Vec::new();
    write_png(&mut encoded, 3, 2, &sdr).unwrap();
    let mut reader = ::png::Decoder::new(Cursor::new(encoded))
        .read_info()
        .unwrap();
    assert!(reader.info().srgb.is_some());
    let mut decoded = vec![0; reader.output_buffer_size()];
    let frame = reader.next_frame(&mut decoded).unwrap();
    assert_eq!(&decoded[..frame.buffer_size()], sdr);
    let mut encoded = Vec::new();
    let mut work = vec![0; layout.work_bytes];
    write_exr(&mut encoded, &request, &layout, &pixels, &mut work).unwrap();
    let channels = decode_exr(&encoded);
    assert_eq!(channels.len(), 10);
    // 独立reader必须读到有限且超过HALF上限的物理值；不能夹值/写Inf。
    assert_eq!(
        channels["R"],
        ("FLOAT", vec![(65504.0f32 * 64.0).to_bits(); 6])
    );
    assert_eq!(channels["A"], ("FLOAT", vec![1.0f32.to_bits(); 6]));
    assert_eq!(channels["B"], ("FLOAT", vec![(-8.0f32).to_bits(); 6]));
    assert_eq!(channels["N.X"], ("HALF", vec![u32::from(normals[0]); 6]));
    assert_eq!(channels["Depth"], ("FLOAT", vec![0.75f32.to_bits(); 6]));
    assert_eq!(channels["ObjectID"], ("UINT", vec![0x12345678; 6]));
    let only = CanvasCaptureRequest {
        channels: CanvasCaptureChannels {
            depth: true,
            ..Default::default()
        },
        ..request.clone()
    };
    let only_layout = CaptureLayout::new(&wgpu::Limits::default(), &only).unwrap();
    let mut encoded = Vec::new();
    write_exr(&mut encoded, &only, &only_layout, &[0; 24], &mut work).unwrap();
    assert_eq!(
        decode_exr(&encoded)
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["Depth"]
    );
    assert!(only_layout.total_bytes < layout.total_bytes);
    let sdr_only = CanvasCaptureRequest {
        channels: CanvasCaptureChannels::SDR,
        ..request.clone()
    };
    assert!(sdr_only.channels.auxiliary_outputs().is_empty());
    let sdr_layout = CaptureLayout::new(&wgpu::Limits::default(), &sdr_only).unwrap();
    assert_eq!(sdr_layout.cpu_bytes, 4 * 3 * 2);
    assert_eq!(sdr_layout.work_bytes, 0);
    assert_eq!(only_layout.work_bytes, 4096 + 4 * 3);
    let limits = wgpu::Limits {
        max_buffer_size: layout.gpu_bytes - 1,
        ..Default::default()
    };
    assert!(CaptureLayout::new(&limits, &request).is_err());
    let invalid = CanvasCaptureRequest {
        rect: PhysicalCanvasRect::new(1, 0, 3, 2),
        ..request
    };
    assert!(CaptureLayout::new(&wgpu::Limits::default(), &invalid).is_err());
}
pub(in crate::canvas_wgpu) fn decode_exr(
    bytes: &[u8],
) -> std::collections::BTreeMap<String, (&'static str, Vec<u32>)> {
    use ::exr::prelude::*;
    let image = read()
        .no_deep_data()
        .largest_resolution_level()
        .all_channels()
        .all_layers()
        .all_attributes()
        .from_buffered(Cursor::new(bytes))
        .unwrap();
    assert_eq!(image.layer_data.len(), 1);
    image.layer_data[0]
        .channel_data
        .list
        .iter()
        .map(|c| {
            let values = match &c.sample_data {
                FlatSamples::F16(v) => ("HALF", v.iter().map(|v| u32::from(v.to_bits())).collect()),
                FlatSamples::F32(v) => ("FLOAT", v.iter().map(|v| v.to_bits()).collect()),
                FlatSamples::U32(v) => ("UINT", v.clone()),
            };
            (c.name.to_string(), values)
        })
        .collect()
}
