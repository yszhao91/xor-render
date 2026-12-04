use super::super::{abi, capture};
#[test]
fn temporal_capture_actual_source_validates_and_keeps_144_16_byte_abi() {
    let module = wgpu::naga::front::wgsl::parse_str(&capture::source()).unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap();
    for (name, expected) in [
        ("PreviousMotionSource", 144),
        ("CaptureModel", 112),
        ("ObjectMeta", 48),
        ("CaptureParams", 16),
    ] {
        let (_, value) = module
            .types
            .iter()
            .find(|(_, value)| value.name.as_deref() == Some(name))
            .unwrap();
        let wgpu::naga::TypeInner::Struct { span, .. } = &value.inner else {
            panic!("实际capture ABI必须为结构体");
        };
        assert_eq!(*span, expected);
    }
    assert_eq!(abi::SOURCE_BYTES, 144);
    assert_eq!(abi::VIEW_BYTES, 128);
    assert_eq!(abi::CAPTURE_BYTES, 16);
    let entry = module
        .entry_points
        .iter()
        .find(|e| e.name == "capture_sources")
        .unwrap();
    assert_eq!(entry.stage, wgpu::naga::ShaderStage::Compute);
    assert_eq!(entry.workgroup_size, [64, 1, 1]);
}
