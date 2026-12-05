//! 独立物理距离半空间与真实作者投影；GPU选择行为仍由公开LOD近面合同验收。
use crate::canvas::author_camera::projection::projection;
use crate::canvas_scene::CanvasProjection;
use rcmg_game::Vec4;

#[test]
fn reverse_lod_near_half_space_keeps_touching_and_crossing_bounds_at_base() {
    // n=8/f=16使Z系数均为二分幂；这些乘加在f32/f64中精确，无需任意容差。
    for value in [
        CanvasProjection::Perspective {
            vertical_fov_degrees: 60.0,
            near: 8.0,
            far: 16.0,
        },
        CanvasProjection::Orthographic {
            vertical_size: 4.0,
            near: 8.0,
            far: 16.0,
        },
    ] {
        let matrix = projection(value, 1.0).unwrap();
        let perspective = matches!(value, CanvasProjection::Perspective { .. });
        for ([first, last], interior) in [
            ([7.0_f32, 9.0_f32], false),
            ([8.0, 8.0], false),
            ([9.0, 10.0], true),
            ([15.0, 17.0], false),
            ([0.0, 2.0], false),
        ] {
            // 深度区间来自实际相机；物理oracle只使用s与作者near/far关系。
            let clips = [first, last].map(|distance| {
                let clip = matrix * Vec4::new(0.0, 0.0, -distance, 1.0);
                let factor = if perspective { 2.0_f64 } else { 0.125 };
                assert_eq!(
                    f64::from(clip.w) - f64::from(clip.z),
                    factor * (f64::from(distance) - 8.0)
                );
                clip
            });
            let w_lo = clips[0].w.min(clips[1].w);
            let z_lo = clips[0].z.min(clips[1].z);
            let z_hi = clips[0].z.max(clips[1].z);
            let near_lo = w_lo - z_hi;
            assert_eq!(near_lo > 0.0 && z_lo > 0.0 && w_lo > 0.0, interior);
            if first >= 7.0 && last <= 9.0 {
                // 原z>0检查会错误接受近面触碰/跨越；该反例必须明确保留。
                assert!(z_lo > 0.0 && w_lo > 0.0);
                assert!(near_lo <= 0.0);
            }
        }
    }
}

#[test]
fn reverse_lod_select_shader_keeps_actual_parameter_abi_and_validates() {
    let source = super::super::shader_source::select();
    let module = wgpu::naga::front::wgsl::parse_str(&source).unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap();
    let (_, parameters) = module
        .types
        .iter()
        .find(|(_, value)| value.name.as_deref() == Some("LodParams"))
        .unwrap();
    let wgpu::naga::TypeInner::Struct { span, .. } = &parameters.inner else {
        panic!("实际LOD参数必须仍是结构体");
    };
    assert_eq!(*span, 224);
    assert!(module.entry_points.iter().any(|entry| {
        entry.name == "select_lod" && entry.stage == wgpu::naga::ShaderStage::Compute
    }));
}
