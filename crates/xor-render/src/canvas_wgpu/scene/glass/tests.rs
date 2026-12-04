//! 精确ABI、获准限额/面积链及全部实际Shader族的独立合同。
use super::*;
use wgpu::naga;
#[test]
fn e78_glass_abi_budget_and_all_actual_shader_families_are_valid() {
    assert_eq!(
        std::mem::size_of::<super::super::materials::MaterialParameters>(),
        224
    );
    assert_eq!(std::mem::size_of::<GlassDraw>(), 64);
    assert_eq!(std::mem::size_of::<owners::GlassView>(), 32);
    let l = wgpu::Limits::default();
    let e = budget::GlassExtent::new(&l, [5, 3]).unwrap();
    assert_eq!(
        (e.mip_count, e.color_bytes, e.depth_bytes),
        (3, (15 + 2 + 1) * 8, 15 * 4)
    );
    let (stride, bytes) = budget::slab(&l, 64, 3).unwrap();
    assert_eq!(stride, u64::from(l.min_uniform_buffer_offset_alignment));
    assert_eq!(bytes, stride * 3);
    let mut weak = l.clone();
    weak.max_uniform_buffer_binding_size = 63;
    assert!(budget::slab(&weak, 64, 1).is_err());
    assert!(budget::GlassExtent::new(&l, [0, 1]).is_err());
    for storage in [false, true] {
        for full in [false, true] {
            for cascades in [false, true] {
                for quality in [
                    crate::production::SpecularAaMode::Disabled,
                    crate::production::SpecularAaMode::Geometric,
                    crate::production::SpecularAaMode::GeometricAndTexture,
                    crate::production::SpecularAaMode::TextureFootprint,
                ] {
                    for family in 0..4 {
                        let source = super::super::pipeline::source_glass::compose(
                            storage,
                            full,
                            cascades,
                            quality,
                            family & 1 != 0,
                            family & 2 != 0,
                        );
                        let module = naga::front::wgsl::parse_str(&source).unwrap_or_else(|e| {
                            panic!(
                                "{storage}/{full}/{cascades}/{quality:?}/{family}: {}",
                                e.emit_to_string(&source)
                            )
                        });
                        naga::valid::Validator::new(
                            naga::valid::ValidationFlags::all(),
                            naga::valid::Capabilities::all(),
                        )
                        .validate(&module)
                        .unwrap();
                        assert!(source.contains("@group(3) @binding(4)"));
                        assert!(source.contains("glass_diffuse_transmission=glass.x"));
                    }
                }
            }
        }
    }
    for msaa in [false, true] {
        let depth = include_str!("shaders/depth.wgsl")
            .replace(
                "DEPTH_TYPE",
                if msaa {
                    "texture_depth_multisampled_2d"
                } else {
                    "texture_depth_2d"
                },
            )
            .replace(
                "DEPTH_LOAD",
                if msaa {
                    "var d=0.0;for(var i=0;i<4;i++){d=max(d,textureLoad(source,p,i));}return d;"
                } else {
                    "return textureLoad(source,p,0);"
                },
            );
        validate(&format!(
            "{}\n{depth}",
            include_str!("shaders/fullscreen.wgsl")
        ));
    }
    validate(&format!(
        "{}\n{}",
        include_str!("shaders/fullscreen.wgsl"),
        include_str!("shaders/pyramid.wgsl")
    ));
}
fn validate(source: &str) {
    let m = naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&m)
    .unwrap();
}
