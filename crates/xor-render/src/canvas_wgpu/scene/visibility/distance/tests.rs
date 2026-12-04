//! 原始bits、scan寻址和所有真实Shader组合的CPU预检；GPU生产证据独立执行。
use super::*;

#[test]
fn shared_distance_lanes_preserve_scan_abi_and_all_actual_shader_domains() {
    let original = [[7, 11, 13, u32::MAX]; 6];
    let mut levels = original;
    let eye = [-100.25, 0.0, 50.125];
    write_lanes(
        &mut levels,
        eye,
        CanvasVisibilityDistance::MaxDistance(75.5),
    );
    for i in 0..6 {
        assert_eq!(&levels[i][..3], &original[i][..3]);
    }
    assert_eq!(&levels[..2], &original[..2]);
    let actual = std::array::from_fn::<_, 4, _>(|i| f32::from_bits(levels[i + 2][3]));
    assert_eq!(actual, [-100.25, 0.0, 50.125, 75.5]);
    write_lanes(&mut levels, eye, CanvasVisibilityDistance::Disabled);
    assert!(levels[2..].iter().all(|level| level[3] == 0));
    for source in [
        super::super::shader_source::source(false),
        super::super::shader_source::source(true),
        super::super::lod::shader_source::count(),
    ] {
        let module = wgpu::naga::front::wgsl::parse_str(&source)
            .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&source)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
    }
}
