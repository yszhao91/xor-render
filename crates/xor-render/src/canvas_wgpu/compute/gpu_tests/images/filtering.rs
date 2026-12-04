use super::*;
fn sampler(linear: bool) -> ComputeSamplerInput {
    let mode = if linear {
        ComputeFilterMode::Linear
    } else {
        ComputeFilterMode::Nearest
    };
    ComputeSamplerInput {
        slot: 2,
        address_u: ComputeAddressMode::ClampToEdge,
        address_v: ComputeAddressMode::ClampToEdge,
        address_w: ComputeAddressMode::ClampToEdge,
        mag_filter: mode,
        min_filter: mode,
        mipmap_filter: ComputeFilterMode::Nearest,
        lod_min: 0.,
        lod_max: 32.,
        anisotropy: 1,
    }
}
pub(in crate::canvas_wgpu::compute::gpu_tests) fn sampling() {
    let context = f::context();
    let project = f::Project::new("image-sampling");
    std::fs::write(project.root.join("Assets/Compute/reverse.wgsl"),"@group(0) @binding(0) var source_image:texture_2d<f32>; @group(0) @binding(1) var smp:sampler; @group(0) @binding(2) var destination:texture_storage_2d<rgba32float,write>; @compute @workgroup_size(1) fn main(){textureStore(destination,vec2i(0),textureSampleLevel(source_image,smp,vec2f(0.5),0.));}").unwrap();
    let source = project.cook("wgsl");
    let mut renderer = f::renderer(&context, f::config());
    let resident = renderer.scene.compute_texture_budget().used_bytes();
    let before = f::charges(&renderer);
    let mut r = ComputeDispatchRequest {
        textures: vec![
            ComputeTextureInput {
                slot: 0,
                dimension: ComputeTextureDimension::D2,
                format: ComputeTextureFormat::Rgba8Unorm,
                extent: [2, 2, 1],
                mips: vec![vec![
                    255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
                ]],
            },
            ComputeTextureInput {
                slot: 1,
                dimension: ComputeTextureDimension::D2,
                format: ComputeTextureFormat::Rgba32Float,
                extent: [1, 1, 1],
                mips: vec![vec![]],
            },
        ],
        samplers: vec![sampler(true)],
        bindings: vec![
            binding(0, 0, ComputeTextureViewDimension::D2),
            ComputeBinding {
                group: 0,
                binding: 1,
                resource: ComputeBindingResource::Sampler { sampler_slot: 2 },
            },
            binding(2, 1, ComputeTextureViewDimension::D2),
        ],
        workgroups: [1; 3],
        texture_readback: vec![
            ComputeTextureReadRange {
                texture_slot: 1,
                mip: 0,
                origin: [0; 3],
                extent: [1; 3],
            },
            ComputeTextureReadRange {
                texture_slot: 0,
                mip: 0,
                origin: [0; 3],
                extent: [2, 2, 1],
            },
        ],
        ..Default::default()
    };
    let prepare = ComputeProgramRequest {
        entry: "main".into(),
        overrides: vec![],
    };
    let p = renderer
        .prepare_compute_program(&source, &prepare, &r)
        .unwrap();
    let result = run(&context, &mut renderer, &p, &r);
    let actual = requests::decode(result.textures()[0].bytes());
    let expected = [0.5f32, 0.5, 0.5, 1.].map(f32::to_bits);
    assert_eq!(result.textures().len(), 2);
    assert_eq!(result.textures()[1].slot(), 0);
    assert_eq!(
        result.textures()[1].bytes(),
        r.textures[0].mips[0].as_slice(),
        "原UNORM8四corner逐字节读回，排除上传/pitch错误"
    );
    // D3D固定格式过滤保证格式级精度；UNORM8一个量阶=1/255，不能按f32 bit-exact。
    // 本fixture每RGB通道只有一次非平凡半权平均，常量alpha仍遵守精确不变量。
    let tolerance = 1.0f64 / 255.0;
    let actual_values = actual
        .iter()
        .copied()
        .map(f32::from_bits)
        .collect::<Vec<_>>();
    for value in &actual_values[..3] {
        assert!(
            value.is_finite()
                && (0.0..=1.0).contains(value)
                && (f64::from(*value) - 0.5).abs() <= tolerance,
            "UNORM8过滤超一个格式量阶: {actual_values:?}"
        );
    }
    assert_eq!(actual[3], expected[3], "常量alpha不放宽");
    let linear = json!({"source_format":"rgba8unorm","source_bytes":r.textures[0].mips[0],"source_readback_bytes":result.textures()[1].bytes(),"actual_bits":actual,"actual_values":actual_values,"expected_bits":expected,"ideal_values":[0.5,0.5,0.5,1.0],"rgb_abs_tolerance":tolerance,"alpha_bit_exact":true,"sequence":result.submission_sequence(),"layout_signature":p.layout_signature()});
    drop(result);
    // 四个不同的half 0/1 corner；相同Sampler与Shader，严格0.5可发现误用nearest。
    r.textures[0].format = ComputeTextureFormat::Rgba16Float;
    let half_corners = [
        [0x3c00u16, 0, 0, 0x3c00],
        [0, 0x3c00, 0, 0x3c00],
        [0, 0, 0x3c00, 0x3c00],
        [0x3c00, 0x3c00, 0x3c00, 0x3c00],
    ];
    r.textures[0].mips[0] = half_corners
        .into_iter()
        .flatten()
        .flat_map(u16::to_le_bytes)
        .collect();
    let count = renderer.scene.compute_test_live_programs();
    let result = run(&context, &mut renderer, &p, &r);
    assert_eq!(
        renderer.scene.compute_test_live_programs(),
        count,
        "兼容BGL换格式/数据复用同Prepared"
    );
    assert_eq!(
        result.textures()[1].bytes(),
        r.textures[0].mips[0].as_slice(),
        "half source字节顺序精确"
    );
    let half_actual = requests::decode(result.textures()[0].bytes());
    assert_eq!(
        half_actual, expected,
        "half 0/1四corner双线性必须严格0.5，未改成常量图弱化"
    );
    let half_linear = json!({"source_format":"rgba16float","source_bytes":r.textures[0].mips[0],"source_readback_bytes":result.textures()[1].bytes(),"actual_bits":half_actual,"expected_bits":expected,"bit_exact":true,"sequence":result.submission_sequence(),"layout_signature":p.layout_signature()});
    drop((result, p));
    assert!(!context
        .device()
        .features()
        .contains(wgpu::Features::FLOAT32_FILTERABLE));
    r.textures[0].format = ComputeTextureFormat::R32Float;
    r.textures[0].mips[0] = [0f32, 1., 2., 3.]
        .into_iter()
        .flat_map(f32::to_le_bytes)
        .collect();
    let count = renderer.scene.compute_test_live_programs();
    let refusal = renderer
        .prepare_compute_program(&source, &prepare, &r)
        .unwrap_err();
    assert!(matches!(refusal, ComputeError::Unsupported(_)));
    assert_eq!(renderer.scene.compute_test_live_programs(), count);
    assert_eq!(f::charges(&renderer), before);
    assert_eq!(
        renderer.scene.compute_texture_budget().used_bytes(),
        resident
    );
    r.samplers[0] = sampler(false);
    let p = renderer
        .prepare_compute_program(&source, &prepare, &r)
        .unwrap();
    let result = run(&context, &mut renderer, &p, &r);
    let actual = requests::decode(result.textures()[0].bytes());
    let expected = [3f32, 0., 0., 1.].map(f32::to_bits);
    assert_eq!(actual, expected);
    project.record("sampling",&json!({"linear":linear,"half_linear":half_linear,"float32_linear_refusal":refusal.to_string(),"nearest_actual_bits":actual,"nearest_expected_bits":expected,"sequence":result.submission_sequence()}));
    drop(result);
    assert_eq!(f::charges(&renderer), before);
    assert_eq!(
        renderer.scene.compute_texture_budget().used_bytes(),
        resident
    );
}
