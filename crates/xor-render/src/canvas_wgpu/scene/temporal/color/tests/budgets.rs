use super::super::{
    abi,
    budget::{ColorLayout, ColorLeases},
};
use crate::canvas_wgpu::resource_budget::ResourceBudget;

#[test]
fn cloud_pair_charges_odd_edges_and_solar_strip_before_commit() {
    for (extent, size) in [([7, 5], [4, 3]), ([1025, 513], [769, 257])] {
        let base = ColorLayout::new(&wgpu::Limits::default(), extent).unwrap();
        let layout = base.with_transport();
        let bytes = u64::from(size[0]) * u64::from(size[1]) * 8;
        assert_eq!(layout.transport, Some((size, bytes)));
        let total = layout.target_bytes().unwrap();
        assert_eq!(total, base.target_bytes().unwrap() + bytes * 2);
        for limit in [total - 1, total] {
            let (budget, _) = ResourceBudget::with_initial(limit, 0);
            let leases = ColorLeases::admit(layout, &budget, &mut Default::default());
            assert_eq!(leases.is_ok(), limit == total);
            drop(leases);
            assert_eq!(budget.used_bytes(), 0);
        }
    }
}

#[test]
fn temporal_color_exact_all_alive_budget_and_last_reader_refund_are_atomic() {
    let layout = ColorLayout::new(&wgpu::Limits::default(), [7, 5]).unwrap();
    let bytes = layout.target_bytes().unwrap();
    assert_eq!(layout.texture_bytes, [280, 140, 140, 35]);
    assert_eq!(bytes, 2 * 595 + 4096);
    for (limit, accepted) in [(bytes, true), (bytes - 1, false)] {
        let (budget, _) = ResourceBudget::with_initial(limit, 0);
        let plan = ColorLeases::admit(layout, &budget, &mut Default::default());
        assert_eq!(plan.is_ok(), accepted);
        if let Ok(plan) = &plan {
            assert_eq!(budget.used_bytes(), bytes);
            let leases = plan
                .input
                .iter()
                .chain(&plan.candidate)
                .chain(std::iter::once(&plan.uniform))
                .collect::<Vec<_>>();
            assert_eq!(leases.len(), 9, "八真纹理与late Uniform都必须有独立票据");
            for (index, lease) in leases.iter().enumerate() {
                for other in &leases[index + 1..] {
                    assert!(!lease.same_allocation(other));
                }
            }
        }
        drop(plan);
        assert_eq!(budget.used_bytes(), 0);
    }
    let (budget, _) = ResourceBudget::with_initial(bytes * 2, 0);
    let first = ColorLeases::admit(layout, &budget, &mut Default::default()).unwrap();
    let immutable = first.candidate.clone();
    // 旧BG实际读四input、candidateColor及UB；别名保owner但不重复收费。
    let reader = (
        first.input.clone(),
        first.candidate[0].clone(),
        first.uniform.clone(),
    );
    drop(first);
    assert_eq!(budget.used_bytes(), bytes);
    let second = ColorLeases::admit(layout, &budget, &mut Default::default()).unwrap();
    assert_eq!(budget.used_bytes(), bytes * 2);
    assert!(ColorLeases::admit(layout, &budget, &mut Default::default()).is_err());
    drop(reader);
    assert_eq!(budget.used_bytes(), bytes + 595);
    assert!(ColorLeases::admit(layout, &budget, &mut Default::default()).is_err());
    drop(immutable);
    let third = ColorLeases::admit(layout, &budget, &mut Default::default()).unwrap();
    drop((third, second));
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn temporal_color_256_byte_cpu_shader_abi_and_device_offsets_are_prevalidated() {
    assert_eq!(abi::UNIFORM_BYTES, 256);
    let source = include_str!("../../../post/temporal_aa/input.wgsl");
    let module = wgpu::naga::front::wgsl::parse_str(source).unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap();
    let (_, ty) = module
        .types
        .iter()
        .find(|(_, ty)| ty.name.as_deref() == Some("TemporalAaView"))
        .unwrap();
    let wgpu::naga::TypeInner::Struct { members, span } = &ty.inner else {
        panic!("真实late Uniform必须为结构体");
    };
    assert_eq!(*span, 256);
    let offsets = [
        std::mem::offset_of!(abi::TemporalColorUniform, previous_raster_view_projection),
        std::mem::offset_of!(
            abi::TemporalColorUniform,
            current_inverse_raster_view_projection
        ),
        std::mem::offset_of!(abi::TemporalColorUniform, current_rect),
        std::mem::offset_of!(abi::TemporalColorUniform, previous_rect),
        std::mem::offset_of!(abi::TemporalColorUniform, current_host),
        std::mem::offset_of!(abi::TemporalColorUniform, previous_host),
        std::mem::offset_of!(abi::TemporalColorUniform, previous_depth_params),
        std::mem::offset_of!(abi::TemporalColorUniform, flags),
        std::mem::offset_of!(abi::TemporalColorUniform, jitter),
        std::mem::offset_of!(abi::TemporalColorUniform, response),
    ];
    assert_eq!(
        members
            .iter()
            .map(|member| member.offset as usize)
            .collect::<Vec<_>>(),
        offsets
    );
    assert_eq!(
        members
            .iter()
            .map(|member| member.name.as_deref().unwrap())
            .collect::<Vec<_>>(),
        [
            "previous_raster_view_projection",
            "current_inverse_raster_view_projection",
            "current_rect",
            "previous_rect",
            "current_host",
            "previous_host",
            "previous_depth_params",
            "flags",
            "jitter",
            "response",
        ]
    );
    let limits = wgpu::Limits {
        min_uniform_buffer_offset_alignment: 512,
        ..Default::default()
    };
    let layout = ColorLayout::new(&limits, [7, 5]).unwrap();
    assert_eq!((layout.view_stride, layout.view_bytes), (512, 8192));
    let limits = wgpu::Limits {
        max_buffer_size: layout.view_bytes - 1,
        ..limits
    };
    assert!(ColorLayout::new(&limits, [7, 5]).is_err());
    let limits = wgpu::Limits {
        max_uniform_buffer_binding_size: 255,
        ..Default::default()
    };
    assert!(ColorLayout::new(&limits, [7, 5]).is_err());
    let limits = wgpu::Limits {
        min_uniform_buffer_offset_alignment: 3,
        ..Default::default()
    };
    assert!(ColorLayout::new(&limits, [7, 5]).is_err());
    let limits = wgpu::Limits::default();
    assert!(ColorLayout::new(&limits, [0, 5]).is_err());
    assert!(ColorLayout::new(&limits, [limits.max_texture_dimension_2d + 1, 5]).is_err());
}
